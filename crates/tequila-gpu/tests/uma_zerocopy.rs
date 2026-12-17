//! Experiment A: Strix Halo UMA zero-copy buffer research using
//! `ID3D12Device3::OpenExistingHeapFromAddress`.
//!
//! Run with:
//!   cargo test --offline -p tequila-gpu --test uma_zerocopy -- --nocapture

#![cfg(windows)]

use std::ffi::c_void;
use std::ptr;
use std::time::Instant;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R32_TYPELESS, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS,
    DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
    DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter1,
    IDXGIAdapter3, IDXGIFactory6,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
use windows::core::Interface;
use windows_sys::Win32::System::Memory::{
    GetWriteWatch, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, ResetWriteWatch,
    VirtualAlloc, VirtualFree,
};

const MEM_WRITE_WATCH: u32 = 0x0020_0000;

struct VirtualBuf {
    ptr: *mut u8,
    len: usize,
}

impl VirtualBuf {
    fn new(len: usize, write_watch: bool) -> Self {
        let mut flags = MEM_RESERVE | MEM_COMMIT;
        if write_watch {
            flags |= MEM_WRITE_WATCH;
        }
        let ptr = unsafe { VirtualAlloc(ptr::null(), len, flags, PAGE_READWRITE) } as *mut u8;
        assert!(!ptr.is_null(), "VirtualAlloc({len}, write_watch={write_watch}) failed");
        Self { ptr, len }
    }

    fn as_u32_slice(&self) -> &[u32] {
        unsafe { std::slice::from_raw_parts(self.ptr as *const u32, self.len / 4) }
    }

    fn as_u32_slice_mut(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr as *mut u32, self.len / 4) }
    }
}

impl Drop for VirtualBuf {
    fn drop(&mut self) {
        unsafe {
            VirtualFree(self.ptr as *mut c_void, 0, MEM_RELEASE);
        }
    }
}

struct GpuHarness {
    adapter: IDXGIAdapter3,
    device: ID3D12Device3,
    queue: ID3D12CommandQueue,
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    fence: ID3D12Fence,
    fence_val: u64,
    event: HANDLE,
}

impl GpuHarness {
    fn new() -> Self {
        unsafe {
            let factory: IDXGIFactory6 =
                CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).expect("CreateDXGIFactory2");
            let mut chosen: Option<IDXGIAdapter1> = None;
            let mut idx = 0;
            while let Ok(a) =
                factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(idx, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
            {
                idx += 1;
                if let Ok(d) = a.GetDesc1()
                    && (d.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32)) == 0
                {
                    let end = d.Description.iter().position(|&c| c == 0).unwrap_or(d.Description.len());
                    let name = String::from_utf16_lossy(&d.Description[..end]);
                    println!(
                        "[Experiment A] Adapter: {name} ({:04X}:{:04X}) Dedicated={} MB Shared={} MB",
                        d.VendorId,
                        d.DeviceId,
                        d.DedicatedVideoMemory >> 20,
                        d.SharedSystemMemory >> 20
                    );
                    chosen = Some(a);
                    break;
                }
            }
            let adapter = chosen.expect("no hardware adapter");
            let mut dev: Option<ID3D12Device3> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut dev).expect("D3D12CreateDevice");
            let device = dev.expect("ID3D12Device3");

            let mut arch = D3D12_FEATURE_DATA_ARCHITECTURE1::default();
            device
                .CheckFeatureSupport(
                    D3D12_FEATURE_ARCHITECTURE1,
                    (&raw mut arch).cast(),
                    size_of_val(&arch) as u32,
                )
                .expect("ARCHITECTURE1");
            println!(
                "[Experiment A] UMA={} CacheCoherentUMA={} IsolatedMMU={}",
                arch.UMA.as_bool(),
                arch.CacheCoherentUMA.as_bool(),
                arch.IsolatedMMU.as_bool()
            );

            let queue: ID3D12CommandQueue = device
                .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                    Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
                    ..Default::default()
                })
                .expect("CreateCommandQueue");
            let allocator: ID3D12CommandAllocator =
                device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).expect("CreateCommandAllocator");
            let list: ID3D12GraphicsCommandList = device
                .CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)
                .expect("CreateCommandList");
            list.Close().expect("Close");

            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).expect("CreateFence");
            let event = CreateEventW(None, false, false, None).expect("CreateEventW");
            let adapter3: IDXGIAdapter3 = adapter.cast().expect("IDXGIAdapter3");
            Self { adapter: adapter3, device, queue, allocator, list, fence, fence_val: 0, event }
        }
    }

    fn execute_and_wait(&mut self) {
        unsafe {
            self.list.Close().expect("list.Close");
            let lists = [Some(self.list.cast::<ID3D12CommandList>().unwrap())];
            self.queue.ExecuteCommandLists(&lists);
            self.fence_val += 1;
            self.queue.Signal(&self.fence, self.fence_val).expect("Signal");
            if self.fence.GetCompletedValue() < self.fence_val {
                self.fence.SetEventOnCompletion(self.fence_val, self.event).expect("SetEventOnCompletion");
                WaitForSingleObject(self.event, INFINITE);
            }
        }
    }

    fn reset(&self) {
        unsafe {
            self.allocator.Reset().expect("allocator.Reset");
            self.list.Reset(&self.allocator, None).expect("list.Reset");
        }
    }

    fn open_heap(&self, buf: &VirtualBuf) -> windows::core::Result<ID3D12Heap> {
        unsafe { self.device.OpenExistingHeapFromAddress::<ID3D12Heap>(buf.ptr as *const c_void) }
    }

    fn place_buffer(
        &self,
        heap: &ID3D12Heap,
        size: u64,
        flags: D3D12_RESOURCE_FLAGS,
    ) -> windows::core::Result<ID3D12Resource> {
        let heap_flags = unsafe { heap.GetDesc().Flags };
        let mut res_flags = flags;
        if (heap_flags.0 & D3D12_HEAP_FLAG_SHARED_CROSS_ADAPTER.0) != 0 {
            res_flags |= D3D12_RESOURCE_FLAG_ALLOW_CROSS_ADAPTER;
        }
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Alignment: 65536,
            Width: size,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: res_flags,
            ..Default::default()
        };
        let mut res: Option<ID3D12Resource> = None;
        unsafe {
            self.device.CreatePlacedResource(
                heap,
                0,
                &desc,
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut res,
            )?;
        }
        Ok(res.expect("ID3D12Resource"))
    }

    fn create_committed_buffer(
        &self,
        heap_type: D3D12_HEAP_TYPE,
        size: u64,
        state: D3D12_RESOURCE_STATES,
        flags: D3D12_RESOURCE_FLAGS,
    ) -> windows::core::Result<ID3D12Resource> {
        let hp = D3D12_HEAP_PROPERTIES {
            Type: heap_type,
            ..Default::default()
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Alignment: 0,
            Width: size,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: flags,
            ..Default::default()
        };
        let mut res: Option<ID3D12Resource> = None;
        unsafe {
            self.device.CreateCommittedResource(&hp, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut res)?;
        }
        Ok(res.expect("ID3D12Resource"))
    }
}

impl Drop for GpuHarness {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.event);
        }
    }
}

#[test]
fn a1_heap_properties_and_write_watch() {
    let gpu = GpuHarness::new();
    let len = 1 << 20; // 1 MiB

    // 1. Plain VirtualAlloc
    let plain = VirtualBuf::new(len, false);
    let heap = gpu.open_heap(&plain).expect("OpenExistingHeapFromAddress(plain)");
    let desc = unsafe { heap.GetDesc() };
    println!(
        "[A1] Plain heap: size={} KiB, Type={:?}, CPUPageProperty={:?}, Pool={:?}, Flags={:?}",
        desc.SizeInBytes >> 10,
        desc.Properties.Type,
        desc.Properties.CPUPageProperty,
        desc.Properties.MemoryPoolPreference,
        desc.Flags
    );
    drop(heap);

    // 2. MEM_WRITE_WATCH VirtualAlloc (what tequila's watch.rs uses!)
    let mut watched = VirtualBuf::new(len, true);
    let watched_res = gpu.open_heap(&watched);
    match watched_res {
        Ok(wheap) => {
            println!("[A1] MEM_WRITE_WATCH OpenExistingHeapFromAddress: SUCCEEDED!");
            unsafe {
                ResetWriteWatch(watched.ptr as *mut c_void, len);
            }
            // Write to page 0 and page 4 (at 16 KiB)
            watched.as_u32_slice_mut()[0] = 0x11223344;
            watched.as_u32_slice_mut()[4096] = 0x55667788;
            let mut addrs = vec![ptr::null_mut::<c_void>(); 64];
            let mut count = addrs.len();
            let mut gran = 0u32;
            let rc = unsafe {
                GetWriteWatch(
                    0,
                    watched.ptr as *mut c_void,
                    len,
                    addrs.as_mut_ptr(),
                    &mut count,
                    &mut gran,
                )
            };
            println!(
                "[A1] GetWriteWatch after OpenExistingHeapFromAddress: rc={rc}, dirty_pages={count}, granularity={gran}B"
            );
            assert_eq!(rc, 0, "GetWriteWatch failed");
            assert!(count >= 2, "expected at least 2 dirty pages, got {count}");
            drop(wheap);
        }
        Err(e) => {
            println!("[A1] MEM_WRITE_WATCH OpenExistingHeapFromAddress: FAILED ({e})");
        }
    }
}

#[test]
fn a2_zero_copy_buffer_copy_and_cache_coherency() {
    let mut gpu = GpuHarness::new();
    let len = 1 << 20; // 1 MiB (262,144 u32s)
    let mut src = VirtualBuf::new(len, false);
    let mut dst = VirtualBuf::new(len, false);

    // Pre-fill dst with sentinel so we know GPU actually wrote it
    dst.as_u32_slice_mut().fill(0xDEAD_DEAD);

    let src_heap = gpu.open_heap(&src).expect("open src heap");
    let dst_heap = gpu.open_heap(&dst).expect("open dst heap");
    let src_buf = gpu.place_buffer(&src_heap, len as u64, D3D12_RESOURCE_FLAG_NONE).expect("place src_buf");
    let dst_buf = gpu
        .place_buffer(&dst_heap, len as u64, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)
        .expect("place dst_buf (UAV)");

    // Round 1: CPU writes directly into VirtualAlloc memory -> GPU copies to dst -> CPU reads directly
    for (i, slot) in src.as_u32_slice_mut().iter_mut().enumerate() {
        *slot = 0xCAFE_0000u32.wrapping_add(i as u32);
    }
    let t0 = Instant::now();
    gpu.reset();
    unsafe {
        gpu.list.CopyBufferRegion(&dst_buf, 0, &src_buf, 0, len as u64);
    }
    gpu.execute_and_wait();
    let dt1 = t0.elapsed();

    let mismatches1 = dst
        .as_u32_slice()
        .iter()
        .enumerate()
        .filter(|&(i, &v)| v != 0xCAFE_0000u32.wrapping_add(i as u32))
        .count();
    println!("[A2] Round 1 (1 MiB zero-copy CopyBufferRegion): {dt1:?}, mismatches={mismatches1}");
    assert_eq!(mismatches1, 0, "Round 1 had {mismatches1} mismatches");

    // Round 2 (Cache coherency stress for CacheCoherentUMA=False!):
    // Touch every cache line of dst to ensure it is hot in CPU L1/L2/L3 cache,
    // overwrite src with new data WITHOUT any manual cache flush, run GPU copy, read dst immediately.
    let checksum: u64 = dst.as_u32_slice().iter().map(|&v| v as u64).sum();
    std::hint::black_box(checksum);

    for (i, slot) in src.as_u32_slice_mut().iter_mut().enumerate() {
        *slot = 0xBEEF_0000u32.wrapping_add(i as u32);
    }
    let t1 = Instant::now();
    gpu.reset();
    unsafe {
        gpu.list.CopyBufferRegion(&dst_buf, 0, &src_buf, 0, len as u64);
    }
    gpu.execute_and_wait();
    let dt2 = t1.elapsed();

    let mismatches2 = dst
        .as_u32_slice()
        .iter()
        .enumerate()
        .filter(|&(i, &v)| v != 0xBEEF_0000u32.wrapping_add(i as u32))
        .count();
    println!(
        "[A2] Round 2 (warm CPU cache coherency stress): {dt2:?}, mismatches={mismatches2}"
    );
    assert_eq!(mismatches2, 0, "Round 2 cache coherency failed with {mismatches2} mismatches!");

    // Round 3: Benchmark 16 MiB zero-copy vs staged UPLOAD->DEFAULT->READBACK (10 iterations)
    let bench_len = 16usize << 20;
    let iters = 10u32;
    let mut zc_src = VirtualBuf::new(bench_len, false);
    let mut zc_dst = VirtualBuf::new(bench_len, false);
    zc_src.as_u32_slice_mut().fill(0x1234_5678);
    zc_dst.as_u32_slice_mut().fill(0);
    let zc_src_heap = gpu.open_heap(&zc_src).expect("open 16MB src");
    let zc_dst_heap = gpu.open_heap(&zc_dst).expect("open 16MB dst");
    let zc_src_buf = gpu.place_buffer(&zc_src_heap, bench_len as u64, D3D12_RESOURCE_FLAG_NONE).expect("place 16MB src");
    let zc_dst_buf = gpu.place_buffer(&zc_dst_heap, bench_len as u64, D3D12_RESOURCE_FLAG_NONE).expect("place 16MB dst");

    // Warmup
    gpu.reset();
    unsafe { gpu.list.CopyBufferRegion(&zc_dst_buf, 0, &zc_src_buf, 0, bench_len as u64); }
    gpu.execute_and_wait();

    let t_zc = Instant::now();
    for _ in 0..iters {
        gpu.reset();
        unsafe { gpu.list.CopyBufferRegion(&zc_dst_buf, 0, &zc_src_buf, 0, bench_len as u64); }
        gpu.execute_and_wait();
    }
    let dt_zc = t_zc.elapsed();

    let st_up = gpu
        .create_committed_buffer(D3D12_HEAP_TYPE_UPLOAD, bench_len as u64, D3D12_RESOURCE_STATE_GENERIC_READ, D3D12_RESOURCE_FLAG_NONE)
        .expect("upload buf");
    let st_def = gpu
        .create_committed_buffer(D3D12_HEAP_TYPE_DEFAULT, bench_len as u64, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_FLAG_NONE)
        .expect("default buf");
    let st_rb = gpu
        .create_committed_buffer(D3D12_HEAP_TYPE_READBACK, bench_len as u64, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_FLAG_NONE)
        .expect("readback buf");
    let mut up_ptr: *mut c_void = ptr::null_mut();
    let mut rb_ptr: *mut c_void = ptr::null_mut();
    unsafe {
        st_up.Map(0, None, Some(&mut up_ptr)).expect("map up");
        st_rb.Map(0, None, Some(&mut rb_ptr)).expect("map rb");
    }

    let t_st = Instant::now();
    for _ in 0..iters {
        unsafe {
            ptr::copy_nonoverlapping(zc_src.ptr, up_ptr as *mut u8, bench_len);
        }
        gpu.reset();
        unsafe {
            gpu.list.CopyBufferRegion(&st_def, 0, &st_up, 0, bench_len as u64);
            let barrier = D3D12_RESOURCE_BARRIER {
                Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
                Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
                Anonymous: D3D12_RESOURCE_BARRIER_0 {
                    Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                        pResource: std::mem::ManuallyDrop::new(Some(st_def.clone())),
                        Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                        StateBefore: D3D12_RESOURCE_STATE_COPY_DEST,
                        StateAfter: D3D12_RESOURCE_STATE_COPY_SOURCE,
                    }),
                },
            };
            gpu.list.ResourceBarrier(&[barrier]);
            gpu.list.CopyBufferRegion(&st_rb, 0, &st_def, 0, bench_len as u64);
        }
        gpu.execute_and_wait();
        unsafe {
            ptr::copy_nonoverlapping(rb_ptr as *const u8, zc_dst.ptr, bench_len);
        }
    }
    let dt_st = t_st.elapsed();
    let zc_ms = dt_zc.as_secs_f64() * 1000.0 / iters as f64;
    let st_ms = dt_st.as_secs_f64() * 1000.0 / iters as f64;
    println!(
        "[A2] 16 MiB roundtrip ({iters}x avg): zero-copy={zc_ms:.2} ms ({:.1} GB/s) vs staged UPLOAD->DEFAULT->READBACK={st_ms:.2} ms ({:.1} GB/s), speedup={:.2}x",
        16.0 / (zc_ms / 1000.0) / 1024.0,
        16.0 / (st_ms / 1000.0) / 1024.0,
        st_ms / zc_ms
    );

    drop(zc_src_buf);
    drop(zc_dst_buf);
    drop(zc_src_heap);
    drop(zc_dst_heap);
    drop(st_up);
    drop(st_def);
    drop(st_rb);
    drop(src_buf);
    drop(dst_buf);
    drop(src_heap);
    drop(dst_heap);
}

#[test]
fn a5_suboffset_partial_commit_and_file_mapping() {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_ALL_ACCESS, MapViewOfFile, UnmapViewOfFile,
    };

    let mut gpu = GpuHarness::new();

    // 1. 4 MiB committed VirtualAlloc: try OpenExistingHeapFromAddress at base AND at +512 KiB interior offset
    let big = VirtualBuf::new(4 << 20, false);
    let h_base = gpu.open_heap(&big);
    println!(
        "[A5.1] 4 MiB VirtualAlloc at base: {:?} (size={} KiB)",
        h_base.as_ref().map(|_| "OK"),
        h_base.as_ref().map(|h| unsafe { h.GetDesc().SizeInBytes >> 10 }).unwrap_or(0)
    );
    let sub_ptr = unsafe { big.ptr.add(512 << 10) };
    let h_sub = unsafe { gpu.device.OpenExistingHeapFromAddress::<ID3D12Heap>(sub_ptr as *const c_void) };
    println!(
        "[A5.1] 4 MiB VirtualAlloc at +512 KiB sub-offset: {:?} (size={} KiB)",
        h_sub.as_ref().map(|_| "OK").map_err(|e| format!("{e}")),
        h_sub.as_ref().map(|h| unsafe { h.GetDesc().SizeInBytes >> 10 }).unwrap_or(0)
    );
    // Also test CreatePlacedResource at offset 512 KiB inside h_base!
    if let Ok(ref hb) = h_base {
        let heap_flags = unsafe { hb.GetDesc().Flags };
        let mut res_flags = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        if (heap_flags.0 & D3D12_HEAP_FLAG_SHARED_CROSS_ADAPTER.0) != 0 {
            res_flags |= D3D12_RESOURCE_FLAG_ALLOW_CROSS_ADAPTER;
        }
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Alignment: 65536,
            Width: 512 << 10,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: res_flags,
            ..Default::default()
        };
        let mut placed: Option<ID3D12Resource> = None;
        let r = unsafe {
            gpu.device
                .CreatePlacedResource(hb, 512 << 10, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut placed)
        };
        println!("[A5.1] CreatePlacedResource at +512 KiB inside base heap: {:?}", r.map(|_| "OK"));
        drop(placed);
    }
    drop(h_sub);
    drop(h_base);
    drop(big);

    // 2. Partial commit: VirtualAlloc(MEM_RESERVE, 4 MiB) + VirtualAlloc(base, 1 MiB, MEM_COMMIT)
    let reserved = unsafe { VirtualAlloc(ptr::null(), 4 << 20, MEM_RESERVE, PAGE_READWRITE) } as *mut u8;
    assert!(!reserved.is_null());
    let committed = unsafe { VirtualAlloc(reserved as *const c_void, 1 << 20, MEM_COMMIT, PAGE_READWRITE) };
    assert!(!committed.is_null());
    let h_partial = unsafe { gpu.device.OpenExistingHeapFromAddress::<ID3D12Heap>(reserved as *const c_void) };
    println!(
        "[A5.2] Partial commit (4 MiB reserved, 1 MiB committed): {:?} (size={} KiB)",
        h_partial.as_ref().map(|_| "OK").map_err(|e| format!("{e}")),
        h_partial.as_ref().map(|h| unsafe { h.GetDesc().SizeInBytes >> 10 }).unwrap_or(0)
    );
    drop(h_partial);
    unsafe { VirtualFree(reserved as *mut c_void, 0, MEM_RELEASE) };

    // 3. CreateFileMappingW + MapViewOfFile (MEM_MAPPED — what xmem.rs physical pages use!)
    let map_len = 1usize << 20;
    let mapping = unsafe {
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            ptr::null(),
            PAGE_READWRITE,
            0,
            map_len as u32,
            ptr::null(),
        )
    };
    assert!(!mapping.is_null(), "CreateFileMappingW failed");
    let view = unsafe { MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, map_len) };
    assert!(!view.Value.is_null(), "MapViewOfFile failed");

    let h_map_addr = unsafe { gpu.device.OpenExistingHeapFromAddress::<ID3D12Heap>(view.Value) };
    println!(
        "[A5.3] MapViewOfFile -> OpenExistingHeapFromAddress: {:?} (size={} KiB)",
        h_map_addr.as_ref().map(|_| "OK").map_err(|e| format!("{e}")),
        h_map_addr.as_ref().map(|h| unsafe { h.GetDesc().SizeInBytes >> 10 }).unwrap_or(0)
    );
    let h_map_handle = unsafe {
        gpu.device
            .OpenExistingHeapFromFileMapping::<ID3D12Heap>(HANDLE(mapping))
    };
    println!(
        "[A5.3] CreateFileMappingW -> OpenExistingHeapFromFileMapping: {:?} (size={} KiB)",
        h_map_handle.as_ref().map(|_| "OK").map_err(|e| format!("{e}")),
        h_map_handle.as_ref().map(|h| unsafe { h.GetDesc().SizeInBytes >> 10 }).unwrap_or(0)
    );

    // If either succeeded, verify live GPU CopyBufferRegion into/out of the mapped view!
    if let Ok(ref hm) = h_map_addr.as_ref().or(h_map_handle.as_ref()) {
        let mut check_dst = VirtualBuf::new(map_len, false);
        check_dst.as_u32_slice_mut().fill(0);
        let mapped_slice = unsafe { std::slice::from_raw_parts_mut(view.Value as *mut u32, map_len / 4) };
        for (i, slot) in mapped_slice.iter_mut().enumerate() {
            *slot = 0xABCD_0000u32.wrapping_add(i as u32);
        }
        let dst_heap = gpu.open_heap(&check_dst).expect("dst heap");
        let src_buf = gpu.place_buffer(hm, map_len as u64, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS).expect("place mapped");
        let dst_buf = gpu.place_buffer(&dst_heap, map_len as u64, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS).expect("place dst");
        gpu.reset();
        unsafe { gpu.list.CopyBufferRegion(&dst_buf, 0, &src_buf, 0, map_len as u64); }
        gpu.execute_and_wait();
        let mismatches = check_dst
            .as_u32_slice()
            .iter()
            .enumerate()
            .filter(|&(i, &v)| v != 0xABCD_0000u32.wrapping_add(i as u32))
            .count();
        println!("[A5.3] GPU CopyBufferRegion from MapViewOfFile heap: mismatches={mismatches}");
        assert_eq!(mismatches, 0);
        drop(src_buf);
        drop(dst_buf);
        drop(dst_heap);
    }

    drop(h_map_addr);
    drop(h_map_handle);
    unsafe {
        let _ = UnmapViewOfFile(view);
        let _ = CloseHandle(HANDLE(mapping));
    }
}

#[test]
fn a4_shader_bandwidth_zerocopy_vs_default() {
    let mut gpu = GpuHarness::new();
    // 64 MiB read buffer -> compute shader sums 16M u32s (64 MiB) per dispatch, 20 dispatches = 1.28 GiB read
    let len = 64usize << 20;
    let dwords = (len / 4) as u32;
    let out_len = 65536usize;

    let mut zc_src = VirtualBuf::new(len, false);
    for (i, slot) in zc_src.as_u32_slice_mut().iter_mut().enumerate() {
        *slot = (i as u32).wrapping_mul(1664525).wrapping_add(1013904223);
    }
    let zc_heap = gpu.open_heap(&zc_src).expect("open 64MB heap");
    let zc_buf = gpu.place_buffer(&zc_heap, len as u64, D3D12_RESOURCE_FLAG_NONE).expect("place 64MB zc");

    // Identical 64 MiB buffer in DEFAULT (L1 dedicated carveout)
    let def_buf = gpu
        .create_committed_buffer(D3D12_HEAP_TYPE_DEFAULT, len as u64, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_FLAG_NONE)
        .expect("default 64MB");
    gpu.reset();
    unsafe { gpu.list.CopyBufferRegion(&def_buf, 0, &zc_buf, 0, len as u64); }
    gpu.execute_and_wait();

    // Small output UAV buffer in DEFAULT
    let out_buf = gpu
        .create_committed_buffer(
            D3D12_HEAP_TYPE_DEFAULT,
            out_len as u64,
            D3D12_RESOURCE_STATE_COMMON,
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        )
        .expect("out UAV");

    // Bandwidth compute shader: each of 65,536 threads reads 256 dwords (1 KiB) coalesced = 64 MiB total
    let hlsl = r#"
ByteAddressBuffer Src : register(t0);
RWByteAddressBuffer Out : register(u0);
[numthreads(64, 1, 1)]
void main(uint3 tid : SV_DispatchThreadID) {
    uint acc = 0;
    uint stride = 65536 * 4;
    uint base = tid.x * 4;
    [loop]
    for (uint k = 0; k < 256; ++k) {
        acc ^= Src.Load(base + k * stride);
    }
    if (tid.x < 16384) {
        Out.Store(tid.x * 4, acc);
    }
}
"#;
    let mut cs_blob = None;
    let mut err_blob = None;
    unsafe {
        D3DCompile(
            hlsl.as_ptr() as *const c_void,
            hlsl.len(),
            None,
            None,
            None,
            windows::core::s!("main"),
            windows::core::s!("cs_5_0"),
            0,
            0,
            &mut cs_blob,
            Some(&mut err_blob),
        )
        .expect("D3DCompile bw shader");
    }
    let cs_blob = cs_blob.expect("cs_blob");

    let ranges = [
        D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: 0,
        },
        D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: 1,
        },
    ];
    let param = D3D12_ROOT_PARAMETER {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
        Anonymous: D3D12_ROOT_PARAMETER_0 {
            DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                NumDescriptorRanges: ranges.len() as u32,
                pDescriptorRanges: ranges.as_ptr(),
            },
        },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    };
    let rs_desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: 1,
        pParameters: &param,
        NumStaticSamplers: 0,
        pStaticSamplers: ptr::null(),
        Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
    };
    let mut rs_blob = None;
    let mut rs_err = None;
    unsafe {
        D3D12SerializeRootSignature(&rs_desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut rs_blob, Some(&mut rs_err))
            .expect("SerializeRS");
    }
    let rs_blob = rs_blob.expect("rs_blob");
    let root_sig: ID3D12RootSignature = unsafe {
        gpu.device
            .CreateRootSignature(0, std::slice::from_raw_parts(rs_blob.GetBufferPointer() as *const u8, rs_blob.GetBufferSize()))
            .expect("CreateRS")
    };
    let pso_desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        pRootSignature: std::mem::ManuallyDrop::new(Some(root_sig.clone())),
        CS: D3D12_SHADER_BYTECODE {
            pShaderBytecode: unsafe { cs_blob.GetBufferPointer() },
            BytecodeLength: unsafe { cs_blob.GetBufferSize() },
        },
        ..Default::default()
    };
    let pso: ID3D12PipelineState = unsafe { gpu.device.CreateComputePipelineState(&pso_desc).expect("CreatePSO") };
    std::mem::ManuallyDrop::into_inner(pso_desc.pRootSignature);

    let desc_heap: ID3D12DescriptorHeap = unsafe {
        gpu.device
            .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: 4,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })
            .expect("CreateDescriptorHeap")
    };
    let inc = unsafe { gpu.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) } as usize;
    let cpu0 = unsafe { desc_heap.GetCPUDescriptorHandleForHeapStart() };
    let gpu0 = unsafe { desc_heap.GetGPUDescriptorHandleForHeapStart() };

    let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_SRV {
                FirstElement: 0,
                NumElements: dwords,
                StructureByteStride: 0,
                Flags: D3D12_BUFFER_SRV_FLAG_RAW,
            },
        },
    };
    let uav_desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_UAV {
                FirstElement: 0,
                NumElements: (out_len / 4) as u32,
                StructureByteStride: 0,
                CounterOffsetInBytes: 0,
                Flags: D3D12_BUFFER_UAV_FLAG_RAW,
            },
        },
    };
    unsafe {
        // Table 0 (slots 0,1): zero-copy L0 SRV + out UAV
        gpu.device.CreateShaderResourceView(&zc_buf, Some(&srv_desc), cpu0);
        gpu.device.CreateUnorderedAccessView(&out_buf, None, Some(&uav_desc), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + inc });
        // Table 1 (slots 2,3): DEFAULT L1 SRV + out UAV
        gpu.device.CreateShaderResourceView(&def_buf, Some(&srv_desc), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + 2 * inc });
        gpu.device.CreateUnorderedAccessView(&out_buf, None, Some(&uav_desc), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + 3 * inc });
    }

    let bench = |gpu: &mut GpuHarness, table_gpu: D3D12_GPU_DESCRIPTOR_HANDLE, dispatches: u32| -> (f64, f64) {
        // Warmup
        gpu.reset();
        unsafe {
            gpu.list.SetComputeRootSignature(&root_sig);
            gpu.list.SetPipelineState(&pso);
            gpu.list.SetDescriptorHeaps(&[Some(desc_heap.clone())]);
            gpu.list.SetComputeRootDescriptorTable(0, table_gpu);
            gpu.list.Dispatch(1024, 1, 1);
        }
        gpu.execute_and_wait();

        let t0 = Instant::now();
        gpu.reset();
        unsafe {
            gpu.list.SetComputeRootSignature(&root_sig);
            gpu.list.SetPipelineState(&pso);
            gpu.list.SetDescriptorHeaps(&[Some(desc_heap.clone())]);
            gpu.list.SetComputeRootDescriptorTable(0, table_gpu);
            for _ in 0..dispatches {
                gpu.list.Dispatch(1024, 1, 1);
            }
        }
        gpu.execute_and_wait();
        let secs = t0.elapsed().as_secs_f64();
        let total_gb = (len as f64 * dispatches as f64) / (1024.0 * 1024.0 * 1024.0);
        (secs * 1000.0 / dispatches as f64, total_gb / secs)
    };

    let (def_ms, def_gbs) = bench(&mut gpu, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: gpu0.ptr + (2 * inc) as u64 }, 32);
    let (zc_ms, zc_gbs) = bench(&mut gpu, gpu0, 32);
    println!("[A4] 64 MiB GPU shader read bandwidth (32 dispatches = 2 GiB read):");
    println!("     DEFAULT (L1 dedicated carveout):        {def_ms:.3} ms/dispatch ({def_gbs:.1} GB/s)");
    println!("     Zero-copy L0 (OpenExistingHeapFromAddr): {zc_ms:.3} ms/dispatch ({zc_gbs:.1} GB/s)  ({:.1}% of L1)", 100.0 * zc_gbs / def_gbs);

    drop(zc_buf);
    drop(zc_heap);
}

#[test]
fn a3_compute_shader_srv_uav_direct_on_virtualalloc() {
    let mut gpu = GpuHarness::new();
    let len = 256 << 10; // 256 KiB = 65,536 dwords
    let count = (len / 4) as u32;

    let mut src = VirtualBuf::new(len, false);
    let mut dst = VirtualBuf::new(len, false);
    for (i, slot) in src.as_u32_slice_mut().iter_mut().enumerate() {
        *slot = (i as u32).wrapping_mul(2654435761);
    }
    dst.as_u32_slice_mut().fill(0);

    let src_heap = gpu.open_heap(&src).expect("open src heap");
    let dst_heap = gpu.open_heap(&dst).expect("open dst heap");
    let src_buf = gpu.place_buffer(&src_heap, len as u64, D3D12_RESOURCE_FLAG_NONE).expect("place src");
    let dst_buf = gpu
        .place_buffer(&dst_heap, len as u64, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)
        .expect("place dst UAV");

    // Compile a simple raw-buffer SRV -> UAV compute shader
    let hlsl = r#"
ByteAddressBuffer Src : register(t0);
RWByteAddressBuffer Dst : register(u0);
[numthreads(64, 1, 1)]
void main(uint3 tid : SV_DispatchThreadID) {
    uint off = tid.x * 4;
    uint v = Src.Load(off);
    Dst.Store(off, (v ^ 0x5A5A5A5A) + 1);
}
"#;
    let mut cs_blob = None;
    let mut err_blob = None;
    unsafe {
        D3DCompile(
            hlsl.as_ptr() as *const c_void,
            hlsl.len(),
            None,
            None,
            None,
            windows::core::s!("main"),
            windows::core::s!("cs_5_0"),
            0,
            0,
            &mut cs_blob,
            Some(&mut err_blob),
        )
        .expect("D3DCompile cs_5_0");
    }
    let cs_blob = cs_blob.expect("cs_blob");

    // Root signature: descriptor table with 1 SRV (t0) + 1 UAV (u0)
    let ranges = [
        D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: 0,
        },
        D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: 1,
        },
    ];
    let param = D3D12_ROOT_PARAMETER {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
        Anonymous: D3D12_ROOT_PARAMETER_0 {
            DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                NumDescriptorRanges: ranges.len() as u32,
                pDescriptorRanges: ranges.as_ptr(),
            },
        },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    };
    let rs_desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: 1,
        pParameters: &param,
        NumStaticSamplers: 0,
        pStaticSamplers: ptr::null(),
        Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
    };
    let mut rs_blob = None;
    let mut rs_err = None;
    unsafe {
        D3D12SerializeRootSignature(&rs_desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut rs_blob, Some(&mut rs_err))
            .expect("SerializeRootSignature");
    }
    let rs_blob = rs_blob.expect("rs_blob");
    let root_sig: ID3D12RootSignature = unsafe {
        gpu.device
            .CreateRootSignature(0, std::slice::from_raw_parts(rs_blob.GetBufferPointer() as *const u8, rs_blob.GetBufferSize()))
            .expect("CreateRootSignature")
    };

    let pso_desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        pRootSignature: std::mem::ManuallyDrop::new(Some(root_sig.clone())),
        CS: D3D12_SHADER_BYTECODE {
            pShaderBytecode: unsafe { cs_blob.GetBufferPointer() },
            BytecodeLength: unsafe { cs_blob.GetBufferSize() },
        },
        ..Default::default()
    };
    let pso: ID3D12PipelineState = unsafe {
        gpu.device.CreateComputePipelineState(&pso_desc).expect("CreateComputePipelineState")
    };
    std::mem::ManuallyDrop::into_inner(pso_desc.pRootSignature);

    let desc_heap: ID3D12DescriptorHeap = unsafe {
        gpu.device
            .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: 2,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })
            .expect("CreateDescriptorHeap")
    };
    let inc = unsafe { gpu.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) };
    let cpu0 = unsafe { desc_heap.GetCPUDescriptorHandleForHeapStart() };
    let cpu1 = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + inc as usize };

    let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_SRV {
                FirstElement: 0,
                NumElements: count,
                StructureByteStride: 0,
                Flags: D3D12_BUFFER_SRV_FLAG_RAW,
            },
        },
    };
    let uav_desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_UAV {
                FirstElement: 0,
                NumElements: count,
                StructureByteStride: 0,
                CounterOffsetInBytes: 0,
                Flags: D3D12_BUFFER_UAV_FLAG_RAW,
            },
        },
    };
    unsafe {
        gpu.device.CreateShaderResourceView(&src_buf, Some(&srv_desc), cpu0);
        gpu.device.CreateUnorderedAccessView(&dst_buf, None, Some(&uav_desc), cpu1);
    }

    let t0 = Instant::now();
    gpu.reset();
    unsafe {
        gpu.list.SetComputeRootSignature(&root_sig);
        gpu.list.SetPipelineState(&pso);
        gpu.list.SetDescriptorHeaps(&[Some(desc_heap.clone())]);
        gpu.list.SetComputeRootDescriptorTable(0, desc_heap.GetGPUDescriptorHandleForHeapStart());
        gpu.list.Dispatch(count / 64, 1, 1);
    }
    gpu.execute_and_wait();
    let dt = t0.elapsed();

    let mismatches = dst
        .as_u32_slice()
        .iter()
        .enumerate()
        .filter(|&(i, &v)| {
            let expected = ((i as u32).wrapping_mul(2654435761) ^ 0x5A5A_5A5A).wrapping_add(1);
            v != expected
        })
        .count();
    println!(
        "[A3] Compute shader SRV->UAV directly on VirtualAlloc ({count} dwords): {dt:?}, mismatches={mismatches}"
    );
    assert_eq!(mismatches, 0, "Compute shader zero-copy UAV write had {mismatches} mismatches!");

    // Warm-cache second compute pass: CPU reads dst, mutates src in place without flushing, GPU dispatches again
    let warm_sum: u64 = dst.as_u32_slice().iter().map(|&v| v as u64).sum();
    std::hint::black_box(warm_sum);
    for (i, slot) in src.as_u32_slice_mut().iter_mut().enumerate() {
        *slot = (i as u32).wrapping_mul(1103515245).wrapping_add(12345);
    }
    let t1 = Instant::now();
    gpu.reset();
    unsafe {
        gpu.list.SetComputeRootSignature(&root_sig);
        gpu.list.SetPipelineState(&pso);
        gpu.list.SetDescriptorHeaps(&[Some(desc_heap.clone())]);
        gpu.list.SetComputeRootDescriptorTable(0, desc_heap.GetGPUDescriptorHandleForHeapStart());
        gpu.list.Dispatch(count / 64, 1, 1);
    }
    gpu.execute_and_wait();
    let dt2 = t1.elapsed();
    let mismatches2 = dst
        .as_u32_slice()
        .iter()
        .enumerate()
        .filter(|&(i, &v)| {
            let src_v = (i as u32).wrapping_mul(1103515245).wrapping_add(12345);
            let expected = (src_v ^ 0x5A5A_5A5A).wrapping_add(1);
            v != expected
        })
        .count();
    println!(
        "[A3] Warm-cache Round 2 compute shader SRV->UAV on VirtualAlloc: {dt2:?}, mismatches={mismatches2}"
    );
    assert_eq!(mismatches2, 0, "Compute shader Round 2 warm-cache coherency failed with {mismatches2} mismatches!");

    drop(src_buf);
    drop(dst_buf);
    drop(src_heap);
    drop(dst_heap);
}

#[test]
#[ignore = "AMD Adrenalin 26.11 rejects UpdateTileMappings with OpenExistingHeapFromAddress cross-adapter heaps (0x887A0005)"]
fn a6_reserved_buffer_over_existing_heaps() {
    let mut gpu = GpuHarness::new();
    let half = 256usize << 10; // 256 KiB = 4 tiles of 64 KiB
    let total = half * 2; // 512 KiB = 8 tiles

    // Simulate two separate VirtualAlloc / MapViewOfFile3 scatter-gather views (like XMemMapPhysicalPages!)
    let mut blk0 = VirtualBuf::new(half, false);
    let mut blk1 = VirtualBuf::new(half, false);
    for (i, slot) in blk0.as_u32_slice_mut().iter_mut().enumerate() {
        *slot = 0x1000_0000u32.wrapping_add(i as u32);
    }
    for (i, slot) in blk1.as_u32_slice_mut().iter_mut().enumerate() {
        *slot = 0x2000_0000u32.wrapping_add(i as u32);
    }

    let heap0 = gpu.open_heap(&blk0).expect("open heap0");
    let heap1 = gpu.open_heap(&blk1).expect("open heap1");

    // Try CreateReservedResource with ALLOW_UNORDERED_ACCESS (and also test with/without CROSS_ADAPTER)
    for cross in [false, true] {
        let mut flags = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        if cross {
            flags |= D3D12_RESOURCE_FLAG_ALLOW_CROSS_ADAPTER;
        }
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Alignment: if cross { 65536 } else { 0 },
            Width: total as u64,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: flags,
            ..Default::default()
        };
        let mut reserved: Option<ID3D12Resource> = None;
        let rc = unsafe {
            gpu.device.CreateReservedResource(&desc, D3D12_RESOURCE_STATE_COMMON, None, &mut reserved)
        };
        println!("[A6] CreateReservedResource(cross={cross}): {rc:?}");
        let Ok(()) = rc else { continue };
        let reserved = reserved.unwrap();

        // Map tiles 0..4 -> heap0, tiles 4..8 -> heap1
        let tiles_per_half = (half / 65536) as u32;
        let coord0 = D3D12_TILED_RESOURCE_COORDINATE { X: 0, Y: 0, Z: 0, Subresource: 0 };
        let coord1 = D3D12_TILED_RESOURCE_COORDINATE { X: tiles_per_half, Y: 0, Z: 0, Subresource: 0 };
        let region = D3D12_TILE_REGION_SIZE {
            NumTiles: tiles_per_half,
            UseBox: false.into(),
            Width: tiles_per_half,
            Height: 1,
            Depth: 1,
        };
        let range_flags = D3D12_TILE_RANGE_FLAG_NONE;
        let heap_offset = 0u32;
        unsafe {
            gpu.queue.UpdateTileMappings(
                &reserved,
                1,
                Some(&coord0),
                Some(&region),
                &heap0,
                1,
                Some(&range_flags),
                Some(&heap_offset),
                Some(&tiles_per_half),
                D3D12_TILE_MAPPING_FLAG_NONE,
            );
            gpu.queue.UpdateTileMappings(
                &reserved,
                1,
                Some(&coord1),
                Some(&region),
                &heap1,
                1,
                Some(&range_flags),
                Some(&heap_offset),
                Some(&tiles_per_half),
                D3D12_TILE_MAPPING_FLAG_NONE,
            );
        }

        // Read back the whole 512 KiB reserved buffer via CopyBufferRegion into a zero-copy dst buffer!
        let mut out = VirtualBuf::new(total, false);
        out.as_u32_slice_mut().fill(0xDEAD_BEEF);
        let out_heap = gpu.open_heap(&out).expect("open out heap");
        let out_buf = gpu.place_buffer(&out_heap, total as u64, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS).expect("place out");

        gpu.reset();
        unsafe {
            gpu.list.CopyBufferRegion(&out_buf, 0, &reserved, 0, total as u64);
        }
        gpu.execute_and_wait();

        let dwords_half = half / 4;
        let mut mm0 = 0usize;
        let mut mm1 = 0usize;
        for i in 0..dwords_half {
            if out.as_u32_slice()[i] != 0x1000_0000u32.wrapping_add(i as u32) {
                mm0 += 1;
            }
            if out.as_u32_slice()[dwords_half + i] != 0x2000_0000u32.wrapping_add(i as u32) {
                mm1 += 1;
            }
        }
        println!("[A6] CopyBufferRegion from ReservedResource(cross={cross}) over 2 OpenExistingHeaps: mm0={mm0}, mm1={mm1}");

        // Now test GPU writing back into the reserved buffer across the boundary!
        let mut pat = VirtualBuf::new(total, false);
        for (i, slot) in pat.as_u32_slice_mut().iter_mut().enumerate() {
            *slot = 0x55AA_0000u32.wrapping_add(i as u32);
        }
        let pat_heap = gpu.open_heap(&pat).expect("open pat heap");
        let pat_buf = gpu.place_buffer(&pat_heap, total as u64, D3D12_RESOURCE_FLAG_NONE).expect("place pat");

        gpu.reset();
        unsafe {
            gpu.list.CopyBufferRegion(&reserved, 0, &pat_buf, 0, total as u64);
        }
        gpu.execute_and_wait();

        let mut wmm0 = 0usize;
        let mut wmm1 = 0usize;
        for i in 0..dwords_half {
            if blk0.as_u32_slice()[i] != 0x55AA_0000u32.wrapping_add(i as u32) {
                wmm0 += 1;
            }
            if blk1.as_u32_slice()[i] != 0x55AA_0000u32.wrapping_add((dwords_half + i) as u32) {
                wmm1 += 1;
            }
        }
        println!("[A6] CopyBufferRegion TO ReservedResource(cross={cross}) -> CPU sees GPU writes: wmm0={wmm0}, wmm1={wmm1}");

        // Unmap tiles cleanly before drop
        let null_flag = D3D12_TILE_RANGE_FLAG_NULL;
        let all_tiles = tiles_per_half * 2;
        let full_region = D3D12_TILE_REGION_SIZE {
            NumTiles: all_tiles,
            UseBox: false.into(),
            Width: all_tiles,
            Height: 1,
            Depth: 1,
        };
        unsafe {
            gpu.queue.UpdateTileMappings(
                &reserved,
                1,
                Some(&coord0),
                Some(&full_region),
                None,
                1,
                Some(&null_flag),
                None,
                Some(&all_tiles),
                D3D12_TILE_MAPPING_FLAG_NONE,
            );
        }
        gpu.reset();
        gpu.execute_and_wait();

        // Restore blk0/blk1 for next iteration
        for (i, slot) in blk0.as_u32_slice_mut().iter_mut().enumerate() {
            *slot = 0x1000_0000u32.wrapping_add(i as u32);
        }
        for (i, slot) in blk1.as_u32_slice_mut().iter_mut().enumerate() {
            *slot = 0x2000_0000u32.wrapping_add(i as u32);
        }
        drop(pat_buf);
        drop(pat_heap);
        drop(out_buf);
        drop(out_heap);
        drop(reserved);
    }
    drop(heap0);
    drop(heap1);
}

#[test]
fn a7_gpu_upload_and_l0_writeback_bench() {
    let mut gpu = GpuHarness::new();
    let len = 64u64 << 20; // 64 MiB

    let query_vmem = |adapter: &IDXGIAdapter3| -> (u64, u64) {
        let mut local = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        let mut non_local = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        unsafe {
            let _ = adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut local);
            let _ = adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, &mut non_local);
        }
        (local.CurrentUsage, non_local.CurrentUsage)
    };

    let mut opt16 = D3D12_FEATURE_DATA_D3D12_OPTIONS16::default();
    unsafe {
        let _ = gpu.device.CheckFeatureSupport(
            D3D12_FEATURE_D3D12_OPTIONS16,
            (&raw mut opt16).cast(),
            size_of_val(&opt16) as u32,
        );
    }
    println!("[A7] GPUUploadHeapSupported={}", opt16.GPUUploadHeapSupported.as_bool());

    // Test CreateHeap(GPU_UPLOAD) + CreatePlacedResource(UAV) + Map()
    let gpu_up_heap_desc = D3D12_HEAP_DESC {
        SizeInBytes: len + (128 << 10),
        Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_GPU_UPLOAD, ..Default::default() },
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    };
    let (l0_a, nl0_a) = query_vmem(&gpu.adapter);
    let mut gu_heap: Option<ID3D12Heap> = None;
    let gu_rc = unsafe { gpu.device.CreateHeap(&gpu_up_heap_desc, &mut gu_heap) };
    let (l0_b, nl0_b) = query_vmem(&gpu.adapter);
    println!(
        "[A7] CreateHeap(GPU_UPLOAD, 64 MiB): {gu_rc:?}, delta LOCAL={} MB, NON_LOCAL={} MB",
        (l0_b as i64 - l0_a as i64) >> 20,
        (nl0_b as i64 - nl0_a as i64) >> 20
    );

    let gu_buf = if let Some(ref h) = gu_heap {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: len,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        };
        let mut b: Option<ID3D12Resource> = None;
        let rc = unsafe { gpu.device.CreatePlacedResource(h, 128 << 10, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut b) };
        println!("[A7] CreatePlacedResource(GPU_UPLOAD + UAV, offset=128KiB): {rc:?}");
        if let Some(ref res) = b {
            let mut p: *mut c_void = ptr::null_mut();
            let mrc = unsafe { res.Map(0, None, Some(&mut p)) };
            println!("[A7] GPU_UPLOAD placed UAV Map(): {mrc:?}, ptr={p:?}");
            if mrc.is_ok() && !p.is_null() {
                let src_mem = vec![0xA5u8; len as usize];
                let t0 = Instant::now();
                unsafe { ptr::copy_nonoverlapping(src_mem.as_ptr(), p as *mut u8, len as usize) };
                let dt = t0.elapsed();
                println!("[A7] CPU memcpy 64 MiB -> GPU_UPLOAD: {:.2} ms ({:.1} GB/s)", dt.as_secs_f64() * 1000.0, (64.0 / 1024.0) / dt.as_secs_f64());
            }
        }
        b
    } else {
        None
    };

    // Test CreateHeap(CUSTOM WRITE_BACK L0) + CreatePlacedResource(UAV) + Map()
    let wb_heap_desc = D3D12_HEAP_DESC {
        SizeInBytes: len + (128 << 10),
        Properties: D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_CUSTOM,
            CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK,
            MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
            ..Default::default()
        },
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    };
    let (l1_a, nl1_a) = query_vmem(&gpu.adapter);
    let mut wb_heap: Option<ID3D12Heap> = None;
    let wb_rc = unsafe { gpu.device.CreateHeap(&wb_heap_desc, &mut wb_heap) };
    let (l1_b, nl1_b) = query_vmem(&gpu.adapter);
    println!(
        "[A7] CreateHeap(CUSTOM WRITE_BACK L0, 64 MiB): {wb_rc:?}, delta LOCAL={} MB, NON_LOCAL={} MB",
        (l1_b as i64 - l1_a as i64) >> 20,
        (nl1_b as i64 - nl1_a as i64) >> 20
    );
    let wb_buf = if let Some(ref h) = wb_heap {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: len,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        };
        let mut b: Option<ID3D12Resource> = None;
        let rc = unsafe { gpu.device.CreatePlacedResource(h, 128 << 10, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut b) };
        println!("[A7] CreatePlacedResource(CUSTOM WB L0 + UAV, offset=128KiB): {rc:?}");
        if let Some(ref res) = b {
            let mut p: *mut c_void = ptr::null_mut();
            let mrc = unsafe { res.Map(0, None, Some(&mut p)) };
            println!("[A7] CUSTOM WB L0 placed UAV Map(): {mrc:?}, ptr={p:?}");
            if mrc.is_ok() && !p.is_null() {
                let src_mem = vec![0x5Au8; len as usize];
                let t0 = Instant::now();
                unsafe { ptr::copy_nonoverlapping(src_mem.as_ptr(), p as *mut u8, len as usize) };
                let dt = t0.elapsed();
                println!("[A7] CPU memcpy 64 MiB -> CUSTOM WB L0: {:.2} ms ({:.1} GB/s)", dt.as_secs_f64() * 1000.0, (64.0 / 1024.0) / dt.as_secs_f64());
            }
        }
        b
    } else {
        None
    };

    // Benchmark GPU shader read bandwidth across DEFAULT, GPU_UPLOAD, CUSTOM WB L0
    let (l2_a, nl2_a) = query_vmem(&gpu.adapter);
    let def_buf = gpu.create_committed_buffer(D3D12_HEAP_TYPE_DEFAULT, len, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS).expect("def");
    let (l2_b, nl2_b) = query_vmem(&gpu.adapter);
    println!(
        "[A7] Committed(DEFAULT, 64 MiB): delta LOCAL={} MB, NON_LOCAL={} MB",
        (l2_b as i64 - l2_a as i64) >> 20,
        (nl2_b as i64 - nl2_a as i64) >> 20
    );

    let out_len = 64u64 << 10;
    let out_buf = gpu.create_committed_buffer(D3D12_HEAP_TYPE_DEFAULT, out_len, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS).expect("out");

    let hlsl = r#"
ByteAddressBuffer Src : register(t0);
RWByteAddressBuffer Out : register(u0);
[numthreads(64, 1, 1)]
void main(uint3 tid : SV_DispatchThreadID) {
    uint base = tid.x * 16;
    uint acc = 0;
    for (uint i = 0; i < 64; i++) {
        uint4 v = Src.Load4(base + i * 1048576);
        acc ^= v.x ^ v.y ^ v.z ^ v.w;
    }
    if (tid.x < 16384) Out.Store(tid.x * 4, acc);
}
"#;
    let mut cs_blob = None;
    unsafe {
        D3DCompile(hlsl.as_ptr() as *const c_void, hlsl.len(), None, None, None, windows::core::s!("main"), windows::core::s!("cs_5_0"), 0, 0, &mut cs_blob, None).expect("compile");
    }
    let cs_blob = cs_blob.unwrap();
    let ranges = [
        D3D12_DESCRIPTOR_RANGE { RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV, NumDescriptors: 1, BaseShaderRegister: 0, RegisterSpace: 0, OffsetInDescriptorsFromTableStart: 0 },
        D3D12_DESCRIPTOR_RANGE { RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV, NumDescriptors: 1, BaseShaderRegister: 0, RegisterSpace: 0, OffsetInDescriptorsFromTableStart: 1 },
    ];
    let param = D3D12_ROOT_PARAMETER {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
        Anonymous: D3D12_ROOT_PARAMETER_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 2, pDescriptorRanges: ranges.as_ptr() } },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    };
    let rs_desc = D3D12_ROOT_SIGNATURE_DESC { NumParameters: 1, pParameters: &param, ..Default::default() };
    let mut rs_blob = None;
    unsafe { D3D12SerializeRootSignature(&rs_desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut rs_blob, None).expect("rs"); }
    let rs_blob = rs_blob.unwrap();
    let root_sig: ID3D12RootSignature = unsafe {
        gpu.device.CreateRootSignature(0, std::slice::from_raw_parts(rs_blob.GetBufferPointer() as *const u8, rs_blob.GetBufferSize())).expect("CreateRS")
    };
    let pso_desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        pRootSignature: std::mem::ManuallyDrop::new(Some(root_sig.clone())),
        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: unsafe { cs_blob.GetBufferPointer() }, BytecodeLength: unsafe { cs_blob.GetBufferSize() } },
        ..Default::default()
    };
    let pso: ID3D12PipelineState = unsafe { gpu.device.CreateComputePipelineState(&pso_desc).expect("pso") };
    std::mem::ManuallyDrop::into_inner(pso_desc.pRootSignature);

    let desc_heap: ID3D12DescriptorHeap = unsafe {
        gpu.device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            NumDescriptors: 6,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
            NodeMask: 0,
        }).expect("dh")
    };
    let inc = unsafe { gpu.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) } as usize;
    let cpu0 = unsafe { desc_heap.GetCPUDescriptorHandleForHeapStart() };
    let gpu0 = unsafe { desc_heap.GetGPUDescriptorHandleForHeapStart() };

    let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_SRV { FirstElement: 0, NumElements: (len / 4) as u32, StructureByteStride: 0, Flags: D3D12_BUFFER_SRV_FLAG_RAW },
        },
    };
    let uav_desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_UAV { FirstElement: 0, NumElements: (out_len / 4) as u32, StructureByteStride: 0, CounterOffsetInBytes: 0, Flags: D3D12_BUFFER_UAV_FLAG_RAW },
        },
    };

    let bench_buf = |gpu: &mut GpuHarness, slot: usize, res: &ID3D12Resource, label: &str| {
        unsafe {
            gpu.device.CreateShaderResourceView(res, Some(&srv_desc), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + slot * inc });
            gpu.device.CreateUnorderedAccessView(&out_buf, None, Some(&uav_desc), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + (slot + 1) * inc });
        }
        let handle = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: gpu0.ptr + (slot * inc) as u64 };
        // Warmup
        gpu.reset();
        unsafe {
            gpu.list.SetComputeRootSignature(&root_sig);
            gpu.list.SetPipelineState(&pso);
            gpu.list.SetDescriptorHeaps(&[Some(desc_heap.clone())]);
            gpu.list.SetComputeRootDescriptorTable(0, handle);
            gpu.list.Dispatch(1024, 1, 1);
        }
        gpu.execute_and_wait();

        let dispatches = 32u32;
        let t0 = Instant::now();
        gpu.reset();
        unsafe {
            gpu.list.SetComputeRootSignature(&root_sig);
            gpu.list.SetPipelineState(&pso);
            gpu.list.SetDescriptorHeaps(&[Some(desc_heap.clone())]);
            gpu.list.SetComputeRootDescriptorTable(0, handle);
            for _ in 0..dispatches {
                gpu.list.Dispatch(1024, 1, 1);
            }
        }
        gpu.execute_and_wait();
        let secs = t0.elapsed().as_secs_f64();
        let gbs = (len as f64 * dispatches as f64) / (1024.0 * 1024.0 * 1024.0) / secs;
        println!("[A7] GPU shader read ({label}): {:.3} ms/dispatch ({gbs:.1} GB/s)", secs * 1000.0 / dispatches as f64);
    };

    bench_buf(&mut gpu, 0, &def_buf, "DEFAULT (L1)");
    if let Some(ref b) = gu_buf {
        bench_buf(&mut gpu, 2, b, "GPU_UPLOAD placed UAV");
    }
    if let Some(ref b) = wb_buf {
        bench_buf(&mut gpu, 4, b, "CUSTOM WRITE_BACK L0 placed UAV");
    }

    drop(gu_buf);
    drop(gu_heap);
    drop(wb_buf);
    drop(wb_heap);
}

#[test]
fn a8_gpu_upload_coherency_and_uav_bench() {
    let mut gpu = GpuHarness::new();
    let lead = 128u64 << 10; // 128 KiB (matches shadow.rs LEAD)
    let len = 16u64 << 20; // 16 MiB (4,194,304 dwords)
    let count = (len / 4) as u32;

    // 1. Create GPU_UPLOAD heap with room for LEAD + 2 regions:
    //    [0..8MiB] = CPU-written SRV region, [8MiB..16MiB] = GPU-written UAV region (like cards_own!)
    let gu_heap_desc = D3D12_HEAP_DESC {
        SizeInBytes: lead + len,
        Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_GPU_UPLOAD, ..Default::default() },
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    };
    let mut gu_heap: Option<ID3D12Heap> = None;
    unsafe { gpu.device.CreateHeap(&gu_heap_desc, &mut gu_heap).expect("CreateHeap GPU_UPLOAD") };
    let gu_heap = gu_heap.unwrap();

    let place_uav = |device: &ID3D12Device3, heap: &ID3D12Heap, offset: u64, width: u64| -> ID3D12Resource {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: width,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        };
        let mut r: Option<ID3D12Resource> = None;
        unsafe { device.CreatePlacedResource(heap, offset, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut r).expect("CreatePlacedResource") };
        r.unwrap()
    };

    // Main fed buffer at LEAD, and an `on_element` alias at LEAD - 64KiB (exactly like Shadow::on_element!)
    let gu_main = place_uav(&gpu.device, &gu_heap, lead, len);
    let gu_alias = place_uav(&gpu.device, &gu_heap, lead - (64 << 10), len + (64 << 10));

    let mut mapped_ptr: *mut c_void = ptr::null_mut();
    unsafe { gu_main.Map(0, None, Some(&mut mapped_ptr)).expect("Map gu_main") };
    let mapped = mapped_ptr as *mut u32;

    // Compile shader: reads from Src (t0) at offset + Alias (t1) at offset+64KiB, writes (a ^ b) to Out (u0) at offset
    let hlsl = r#"
ByteAddressBuffer Main : register(t0);
ByteAddressBuffer Alias : register(t1);
RWByteAddressBuffer Out : register(u0);
[numthreads(64, 1, 1)]
void main(uint3 tid : SV_DispatchThreadID) {
    uint i = tid.x;
    uint off = i * 4;
    uint a = Main.Load(off);
    uint b = Alias.Load(off + 65536);
    Out.Store(off, (a == b) ? (a ^ 0x5A5A5A5A) : 0xBAD00000);
}
"#;
    let mut cs_blob = None;
    unsafe {
        D3DCompile(hlsl.as_ptr() as *const c_void, hlsl.len(), None, None, None, windows::core::s!("main"), windows::core::s!("cs_5_0"), 0, 0, &mut cs_blob, None).expect("compile");
    }
    let cs_blob = cs_blob.unwrap();
    let ranges = [
        D3D12_DESCRIPTOR_RANGE { RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV, NumDescriptors: 2, BaseShaderRegister: 0, RegisterSpace: 0, OffsetInDescriptorsFromTableStart: 0 },
        D3D12_DESCRIPTOR_RANGE { RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV, NumDescriptors: 1, BaseShaderRegister: 0, RegisterSpace: 0, OffsetInDescriptorsFromTableStart: 2 },
    ];
    let param = D3D12_ROOT_PARAMETER {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
        Anonymous: D3D12_ROOT_PARAMETER_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 2, pDescriptorRanges: ranges.as_ptr() } },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    };
    let rs_desc = D3D12_ROOT_SIGNATURE_DESC { NumParameters: 1, pParameters: &param, ..Default::default() };
    let mut rs_blob = None;
    unsafe { D3D12SerializeRootSignature(&rs_desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut rs_blob, None).expect("rs"); }
    let rs_blob = rs_blob.unwrap();
    let root_sig: ID3D12RootSignature = unsafe {
        gpu.device.CreateRootSignature(0, std::slice::from_raw_parts(rs_blob.GetBufferPointer() as *const u8, rs_blob.GetBufferSize())).expect("CreateRS")
    };
    let pso_desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        pRootSignature: std::mem::ManuallyDrop::new(Some(root_sig.clone())),
        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: unsafe { cs_blob.GetBufferPointer() }, BytecodeLength: unsafe { cs_blob.GetBufferSize() } },
        ..Default::default()
    };
    let pso: ID3D12PipelineState = unsafe { gpu.device.CreateComputePipelineState(&pso_desc).expect("pso") };
    std::mem::ManuallyDrop::into_inner(pso_desc.pRootSignature);

    let desc_heap: ID3D12DescriptorHeap = unsafe {
        gpu.device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            NumDescriptors: 9,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
            NodeMask: 0,
        }).expect("dh")
    };
    let inc = unsafe { gpu.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) } as usize;
    let cpu0 = unsafe { desc_heap.GetCPUDescriptorHandleForHeapStart() };
    let gpu0 = unsafe { desc_heap.GetGPUDescriptorHandleForHeapStart() };

    let half_dwords = count / 2; // 2M dwords = 8 MiB
    let srv_main = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_SRV { FirstElement: 0, NumElements: half_dwords, StructureByteStride: 0, Flags: D3D12_BUFFER_SRV_FLAG_RAW },
        },
    };
    let srv_alias = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_SRV { FirstElement: 0, NumElements: half_dwords + 16384, StructureByteStride: 0, Flags: D3D12_BUFFER_SRV_FLAG_RAW },
        },
    };
    let uav_out = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_UAV { FirstElement: half_dwords as u64, NumElements: half_dwords, StructureByteStride: 0, CounterOffsetInBytes: 0, Flags: D3D12_BUFFER_UAV_FLAG_RAW },
        },
    };

    // Readback buffer so we verify GPU UAV output without slow CPU read from WC GPU_UPLOAD
    let rb = gpu.create_committed_buffer(D3D12_HEAP_TYPE_READBACK, len / 2, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_FLAG_NONE).expect("rb");
    let mut rb_ptr: *mut c_void = ptr::null_mut();
    unsafe { rb.Map(0, None, Some(&mut rb_ptr)).expect("map rb") };
    let rb_slice = unsafe { std::slice::from_raw_parts(rb_ptr as *const u32, half_dwords as usize) };

    unsafe {
        gpu.device.CreateShaderResourceView(&gu_main, Some(&srv_main), cpu0);
        gpu.device.CreateShaderResourceView(&gu_alias, Some(&srv_alias), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + inc });
        gpu.device.CreateUnorderedAccessView(&gu_main, None, Some(&uav_out), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + 2 * inc });
    }

    // Back-to-back coherency rounds: CPU writes directly into persistently mapped GPU_UPLOAD, GPU reads via main AND alias, writes UAV to second half of SAME GPU_UPLOAD buffer!
    for round in 0u32..3 {
        let seed = 0x1111_0000u32.wrapping_mul(round + 1);
        let src_vec: Vec<u32> = (0..half_dwords).map(|i| seed.wrapping_add(i)).collect();
        unsafe { ptr::copy_nonoverlapping(src_vec.as_ptr(), mapped, half_dwords as usize) };
        std::sync::atomic::fence(std::sync::atomic::Ordering::Release);

        gpu.reset();
        unsafe {
            gpu.list.SetComputeRootSignature(&root_sig);
            gpu.list.SetPipelineState(&pso);
            gpu.list.SetDescriptorHeaps(&[Some(desc_heap.clone())]);
            gpu.list.SetComputeRootDescriptorTable(0, gpu0);
            gpu.list.Dispatch(half_dwords / 64, 1, 1);
            let uav_bar = D3D12_RESOURCE_BARRIER { Type: D3D12_RESOURCE_BARRIER_TYPE_UAV, ..Default::default() };
            gpu.list.ResourceBarrier(&[uav_bar]);
            gpu.list.CopyBufferRegion(&rb, 0, &gu_main, len / 2, len / 2);
        }
        gpu.execute_and_wait();

        let mismatches = rb_slice
            .iter()
            .enumerate()
            .filter(|&(i, &v)| v != (seed.wrapping_add(i as u32) ^ 0x5A5A_5A5A))
            .count();
        println!("[A8] Round {round} GPU_UPLOAD persistent-map + on_element alias + UAV write: mismatches={mismatches}");
        assert_eq!(mismatches, 0, "Round {round} had {mismatches} mismatches!");
    }

    // Now benchmark GPU UAV read+write bandwidth: DEFAULT vs GPU_UPLOAD vs CUSTOM WRITE_BACK L0 (8 MiB read + 8 MiB write x 64 dispatches = 1 GiB R+W)
    let def_buf = gpu.create_committed_buffer(D3D12_HEAP_TYPE_DEFAULT, len, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS).expect("def");
    let wb_heap_desc = D3D12_HEAP_DESC {
        SizeInBytes: len,
        Properties: D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_CUSTOM,
            CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK,
            MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
            ..Default::default()
        },
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    };
    let mut wb_heap: Option<ID3D12Heap> = None;
    unsafe { gpu.device.CreateHeap(&wb_heap_desc, &mut wb_heap).expect("wb heap") };
    let wb_heap = wb_heap.unwrap();
    let wb_buf = place_uav(&gpu.device, &wb_heap, 0, len);

    let bench_rw = |gpu: &mut GpuHarness, slot: usize, res: &ID3D12Resource, label: &str| {
        unsafe {
            gpu.device.CreateShaderResourceView(res, Some(&srv_main), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + slot * inc });
            gpu.device.CreateShaderResourceView(res, Some(&srv_main), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + (slot + 1) * inc });
            gpu.device.CreateUnorderedAccessView(res, None, Some(&uav_out), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + (slot + 2) * inc });
        }
        let handle = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: gpu0.ptr + (slot * inc) as u64 };
        gpu.reset();
        unsafe {
            gpu.list.SetComputeRootSignature(&root_sig);
            gpu.list.SetPipelineState(&pso);
            gpu.list.SetDescriptorHeaps(&[Some(desc_heap.clone())]);
            gpu.list.SetComputeRootDescriptorTable(0, handle);
            gpu.list.Dispatch(half_dwords / 64, 1, 1);
        }
        gpu.execute_and_wait();

        let dispatches = 64u32;
        let t0 = Instant::now();
        gpu.reset();
        unsafe {
            gpu.list.SetComputeRootSignature(&root_sig);
            gpu.list.SetPipelineState(&pso);
            gpu.list.SetDescriptorHeaps(&[Some(desc_heap.clone())]);
            gpu.list.SetComputeRootDescriptorTable(0, handle);
            for _ in 0..dispatches {
                gpu.list.Dispatch(half_dwords / 64, 1, 1);
            }
        }
        gpu.execute_and_wait();
        let secs = t0.elapsed().as_secs_f64();
        let total_gb = (len as f64 * dispatches as f64) / (1024.0 * 1024.0 * 1024.0); // 8 MiB read + 8 MiB write = 16 MiB traffic/dispatch
        println!("[A8] GPU SRV->UAV bandwidth ({label}): {:.3} ms/dispatch ({:.1} GB/s)", secs * 1000.0 / dispatches as f64, total_gb / secs);
    };

    bench_rw(&mut gpu, 3, &def_buf, "DEFAULT (L1)");
    bench_rw(&mut gpu, 0, &gu_main, "GPU_UPLOAD placed UAV");
    bench_rw(&mut gpu, 6, &wb_buf, "CUSTOM WB L0 placed UAV");

    // Verify COPY queue CopyBufferRegion from UPLOAD -> GPU_UPLOAD placed UAV works cleanly!
    let copy_queue: ID3D12CommandQueue = unsafe {
        gpu.device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_COPY, ..Default::default() }).expect("copy_queue")
    };
    let copy_alloc: ID3D12CommandAllocator = unsafe { gpu.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COPY).expect("copy_alloc") };
    let copy_list: ID3D12GraphicsCommandList = unsafe { gpu.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COPY, &copy_alloc, None).expect("copy_list") };
    let up_buf = gpu.create_committed_buffer(D3D12_HEAP_TYPE_UPLOAD, 65536, D3D12_RESOURCE_STATE_GENERIC_READ, D3D12_RESOURCE_FLAG_NONE).expect("up");
    let mut up_p: *mut c_void = ptr::null_mut();
    unsafe {
        up_buf.Map(0, None, Some(&mut up_p)).expect("map up");
        std::slice::from_raw_parts_mut(up_p as *mut u32, 16384).fill(0xCAFE_BABE);
        copy_list.CopyBufferRegion(&gu_main, 0, &up_buf, 0, 65536);
        copy_list.Close().expect("copy close");
        copy_queue.ExecuteCommandLists(&[Some(copy_list.cast().unwrap())]);
        gpu.fence_val += 1;
        copy_queue.Signal(&gpu.fence, gpu.fence_val).expect("copy signal");
        if gpu.fence.GetCompletedValue() < gpu.fence_val {
            gpu.fence.SetEventOnCompletion(gpu.fence_val, gpu.event).expect("copy event");
            WaitForSingleObject(gpu.event, INFINITE);
        }
    }
    gpu.reset();
    unsafe { gpu.list.CopyBufferRegion(&rb, 0, &gu_main, 0, 65536); }
    gpu.execute_and_wait();
    let copy_mm = rb_slice[..16384].iter().filter(|&&v| v != 0xCAFE_BABE).count();
    println!("[A8] COPY queue UPLOAD -> GPU_UPLOAD placed UAV CopyBufferRegion: mismatches={copy_mm}");
    assert_eq!(copy_mm, 0, "COPY queue -> GPU_UPLOAD failed!");

    drop(wb_buf);
    drop(wb_heap);
    drop(gu_alias);
    drop(gu_main);
    drop(gu_heap);
}

#[test]
fn a9_custom_wb_l0_coherency_and_diff_copy() {
    let mut gpu = GpuHarness::new();
    let len = 8u64 << 20; // 8 MiB (4 MiB SRV + 4 MiB UAV)
    let half = (len / 2) as usize;
    let half_dwords = half / 4;

    let wb_heap_desc = D3D12_HEAP_DESC {
        SizeInBytes: len,
        Properties: D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_CUSTOM,
            CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK,
            MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
            ..Default::default()
        },
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    };
    let mut wb_heap: Option<ID3D12Heap> = None;
    unsafe { gpu.device.CreateHeap(&wb_heap_desc, &mut wb_heap).expect("CreateHeap CUSTOM WB L0") };
    let wb_heap = wb_heap.unwrap();

    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: len,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let mut wb_buf: Option<ID3D12Resource> = None;
    unsafe {
        gpu.device
            .CreatePlacedResource(&wb_heap, 0, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut wb_buf)
            .expect("CreatePlacedResource WB L0");
    }
    let wb_buf = wb_buf.unwrap();
    let mut mapped_ptr: *mut c_void = ptr::null_mut();
    unsafe { wb_buf.Map(0, None, Some(&mut mapped_ptr)).expect("Map WB L0") };
    let mapped_u32 = unsafe { std::slice::from_raw_parts_mut(mapped_ptr as *mut u32, half_dwords) };

    let hlsl = r#"
ByteAddressBuffer Src : register(t0);
RWByteAddressBuffer Out : register(u0);
[numthreads(64, 1, 1)]
void main(uint3 tid : SV_DispatchThreadID) {
    uint off = tid.x * 4;
    uint a = Src.Load(off);
    Out.Store(off, a ^ 0xA5A55A5A);
}
"#;
    let mut cs_blob = None;
    unsafe {
        D3DCompile(hlsl.as_ptr() as *const c_void, hlsl.len(), None, None, None, windows::core::s!("main"), windows::core::s!("cs_5_0"), 0, 0, &mut cs_blob, None).expect("compile");
    }
    let cs_blob = cs_blob.unwrap();
    let ranges = [
        D3D12_DESCRIPTOR_RANGE { RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV, NumDescriptors: 1, BaseShaderRegister: 0, RegisterSpace: 0, OffsetInDescriptorsFromTableStart: 0 },
        D3D12_DESCRIPTOR_RANGE { RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV, NumDescriptors: 1, BaseShaderRegister: 0, RegisterSpace: 0, OffsetInDescriptorsFromTableStart: 1 },
    ];
    let param = D3D12_ROOT_PARAMETER {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
        Anonymous: D3D12_ROOT_PARAMETER_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 2, pDescriptorRanges: ranges.as_ptr() } },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    };
    let rs_desc = D3D12_ROOT_SIGNATURE_DESC { NumParameters: 1, pParameters: &param, ..Default::default() };
    let mut rs_blob = None;
    unsafe { D3D12SerializeRootSignature(&rs_desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut rs_blob, None).expect("rs"); }
    let rs_blob = rs_blob.unwrap();
    let root_sig: ID3D12RootSignature = unsafe {
        gpu.device.CreateRootSignature(0, std::slice::from_raw_parts(rs_blob.GetBufferPointer() as *const u8, rs_blob.GetBufferSize())).expect("CreateRS")
    };
    let pso_desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        pRootSignature: std::mem::ManuallyDrop::new(Some(root_sig.clone())),
        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: unsafe { cs_blob.GetBufferPointer() }, BytecodeLength: unsafe { cs_blob.GetBufferSize() } },
        ..Default::default()
    };
    let pso: ID3D12PipelineState = unsafe { gpu.device.CreateComputePipelineState(&pso_desc).expect("pso") };
    std::mem::ManuallyDrop::into_inner(pso_desc.pRootSignature);

    let desc_heap: ID3D12DescriptorHeap = unsafe {
        gpu.device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            NumDescriptors: 2,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
            NodeMask: 0,
        }).expect("dh")
    };
    let inc = unsafe { gpu.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) } as usize;
    let cpu0 = unsafe { desc_heap.GetCPUDescriptorHandleForHeapStart() };
    let gpu0 = unsafe { desc_heap.GetGPUDescriptorHandleForHeapStart() };

    let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_SRV { FirstElement: 0, NumElements: half_dwords as u32, StructureByteStride: 0, Flags: D3D12_BUFFER_SRV_FLAG_RAW },
        },
    };
    let uav_desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: DXGI_FORMAT_R32_TYPELESS,
        ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
            Buffer: D3D12_BUFFER_UAV { FirstElement: half_dwords as u64, NumElements: half_dwords as u32, StructureByteStride: 0, CounterOffsetInBytes: 0, Flags: D3D12_BUFFER_UAV_FLAG_RAW },
        },
    };
    unsafe {
        gpu.device.CreateShaderResourceView(&wb_buf, Some(&srv_desc), cpu0);
        gpu.device.CreateUnorderedAccessView(&wb_buf, None, Some(&uav_desc), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu0.ptr + inc });
    }

    let mut title = vec![0u32; half_dwords];
    let out_u32 = unsafe { std::slice::from_raw_parts((mapped_ptr as *const u32).add(half_dwords), half_dwords) };

    for round in 0u32..3 {
        // Warm CPU caches by reading mapped_u32, then mutate only a 25% slice on rounds 1 & 2!
        let start = if round == 0 { 0 } else { (round as usize * half_dwords / 4) % half_dwords };
        let end = if round == 0 { half_dwords } else { (start + half_dwords / 4).min(half_dwords) };
        let seed = 0x3333_0000u32.wrapping_mul(round + 1);
        for i in start..end {
            title[i] = seed.wrapping_add(i as u32);
        }
        // Diff-copy ONLY changed 64-byte chunks (simulating open-lock ring!)
        let t0 = Instant::now();
        let mut copied_bytes = 0usize;
        for chunk in 0..(half_dwords / 16) {
            let off = chunk * 16;
            if mapped_u32[off..off + 16] != title[off..off + 16] {
                mapped_u32[off..off + 16].copy_from_slice(&title[off..off + 16]);
                copied_bytes += 64;
            }
        }
        let dt_diff = t0.elapsed();
        std::sync::atomic::fence(std::sync::atomic::Ordering::Release);

        gpu.reset();
        unsafe {
            gpu.list.SetComputeRootSignature(&root_sig);
            gpu.list.SetPipelineState(&pso);
            gpu.list.SetDescriptorHeaps(&[Some(desc_heap.clone())]);
            gpu.list.SetComputeRootDescriptorTable(0, gpu0);
            gpu.list.Dispatch((half_dwords / 64) as u32, 1, 1);
        }
        gpu.execute_and_wait();

        // Read UAV output DIRECTLY from CUSTOM WRITE_BACK L0 (no readback buffer!)
        let mismatches = out_u32
            .iter()
            .enumerate()
            .filter(|&(i, &v)| v != (title[i] ^ 0xA5A5_5A5A))
            .count();
        println!(
            "[A9] Round {round} CUSTOM WB L0 diff-copy ({:.2} MB copied in {:.3} ms) -> GPU SRV/UAV -> direct CPU read: mismatches={mismatches}",
            copied_bytes as f64 / 1e6,
            dt_diff.as_secs_f64() * 1000.0
        );
        assert_eq!(mismatches, 0, "Round {round} CUSTOM WB L0 coherency failed with {mismatches} mismatches!");
    }

    drop(wb_buf);
    drop(wb_heap);
}

/// A10: Verify cached `OpenExistingHeapFromAddress` with two overlapping placed
/// `bufobj`-style buffers at non-64 KiB `head` offsets (`0x100` and `0x500`)
/// inside the same 64 KiB page of a committed `VirtualAlloc` heap, mutated on
/// CPU across multiple rounds and read by the GPU with zero copies.
#[test]
fn a10_bufobj_suboffset_overlapping_zerocopy() {
    let mut gpu = GpuHarness::new();
    let alloc = VirtualBuf::new(1 << 20, false); // 1 MiB committed VirtualAlloc
    let dst = VirtualBuf::new(64 << 10, false);

    let heap: ID3D12Heap = unsafe {
        gpu.device
            .OpenExistingHeapFromAddress(alloc.ptr as *const c_void)
            .expect("OpenExistingHeapFromAddress failed")
    };
    let dst_heap: ID3D12Heap = unsafe {
        gpu.device
            .OpenExistingHeapFromAddress(dst.ptr as *const c_void)
            .expect("OpenExistingHeapFromAddress dst failed")
    };

    let aligned_offset = 64u64 << 10;
    let placed_size = 64u64 << 10;
    let heap_flags = unsafe { heap.GetDesc().Flags };
    let mut res_flags = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
    if (heap_flags.0 & D3D12_HEAP_FLAG_SHARED_CROSS_ADAPTER.0) != 0 {
        res_flags |= D3D12_RESOURCE_FLAG_ALLOW_CROSS_ADAPTER;
    }
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Alignment: 65536,
        Width: placed_size,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: res_flags,
        ..Default::default()
    };
    let mut buf_a: Option<ID3D12Resource> = None;
    let mut buf_b: Option<ID3D12Resource> = None;
    let mut dst_buf: Option<ID3D12Resource> = None;
    unsafe {
        gpu.device
            .CreatePlacedResource(&heap, aligned_offset, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut buf_a)
            .expect("place buf_a");
        gpu.device
            .CreatePlacedResource(&heap, aligned_offset, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut buf_b)
            .expect("place buf_b");
        gpu.device
            .CreatePlacedResource(&dst_heap, 0, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut dst_buf)
            .expect("place dst_buf");
    }
    let buf_a = buf_a.unwrap();
    let buf_b = buf_b.unwrap();
    let dst_buf = dst_buf.unwrap();

    let head_a = 0x100usize; // 256 bytes (not 64 KiB aligned!)
    let head_b = 0x500usize; // 1280 bytes (same 64 KiB page as buf_a!)
    let len_bytes = 512usize; // 128 dwords each

    for round in 0u32..3 {
        let base_a = aligned_offset as usize + head_a;
        let base_b = aligned_offset as usize + head_b;
        let slice_a = unsafe { std::slice::from_raw_parts_mut(alloc.ptr.add(base_a) as *mut u32, len_bytes / 4) };
        let slice_b = unsafe { std::slice::from_raw_parts_mut(alloc.ptr.add(base_b) as *mut u32, len_bytes / 4) };
        for i in 0..(len_bytes / 4) {
            slice_a[i] = 0xA000_0000u32.wrapping_add(round << 16).wrapping_add(i as u32);
            slice_b[i] = 0xB000_0000u32.wrapping_add(round << 16).wrapping_add(i as u32);
        }
        std::sync::atomic::fence(std::sync::atomic::Ordering::Release);

        gpu.reset();
        unsafe {
            gpu.list.CopyBufferRegion(&dst_buf, 0, &buf_a, head_a as u64, len_bytes as u64);
            gpu.list.CopyBufferRegion(&dst_buf, len_bytes as u64, &buf_b, head_b as u64, len_bytes as u64);
        }
        gpu.execute_and_wait();

        let out = dst.as_u32_slice();
        let mut mismatches = 0usize;
        for i in 0..(len_bytes / 4) {
            if out[i] != 0xA000_0000u32.wrapping_add(round << 16).wrapping_add(i as u32) {
                mismatches += 1;
            }
            if out[len_bytes / 4 + i] != 0xB000_0000u32.wrapping_add(round << 16).wrapping_add(i as u32) {
                mismatches += 1;
            }
        }
        println!("[A10] Round {round} overlapping sub-64KiB zero-copy bufobj (head 0x100 & 0x500): mismatches={mismatches}");
        assert_eq!(mismatches, 0, "A10 round {round} failed with {mismatches} mismatches");
    }
}

//! Experiment A: Strix Halo UMA zero-copy buffer research using
//! `ID3D12Device3::OpenExistingHeapFromAddress`.
//!
//! Run with:
//!   cargo test --offline -p larp-gpu --test uma_zerocopy -- --nocapture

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
    DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1, IDXGIFactory6,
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
            Self { device, queue, allocator, list, fence, fence_val: 0, event }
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

    // 2. MEM_WRITE_WATCH VirtualAlloc (what larp's watch.rs uses!)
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

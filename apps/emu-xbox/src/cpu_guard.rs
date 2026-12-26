//! Fail-fast pre-CRT `CPUID` + `XGETBV` ISA guard for microarchitecture-tuned
//! builds (`znver5`, `alderlake`, `x86-64-v3`).
//!
//! When built with `-C target-cpu=znver5`, `is_x86_feature_detected!` constant-
//! folds features such as `avxvnni` to `true`, so a non-Zen-5 CPU would crash
//! later with `STATUS_ILLEGAL_INSTRUCTION` (`0xC000001D`). Running raw `CPUID`
//! and `XGETBV` in `.CRT$XIAA` reports missing features immediately instead.

/// Minimum ISA level required by the compiled binary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequiredIsa {
    /// Baseline x86-64 (SSE2).
    Generic,
    /// `x86-64-v3` (AVX2, FMA, BMI1/2, F16C, LZCNT, MOVBE, POPCNT).
    X86_64V3,
    /// `alderlake` (Intel 12th gen+).
    AlderLake,
    /// `znver5` (AMD Zen 5: AVX-512 + VEX AVX-VNNI + VP2INTERSECT).
    Znver5,
}

impl RequiredIsa {
    #[must_use]
    pub const fn compiled() -> Self {
        if cfg!(all(
            target_feature = "avx512f",
            any(target_feature = "avxvnni", target_feature = "avx512vp2intersect")
        )) {
            Self::Znver5
        } else if cfg!(target_feature = "avxvnni") {
            Self::AlderLake
        } else if cfg!(target_feature = "avx2") {
            Self::X86_64V3
        } else {
            Self::Generic
        }
    }

    const fn feature_mask(self) -> u64 {
        match self {
            Self::Generic => 0,
            Self::X86_64V3 => 0x003F_00FF,
            Self::AlderLake => 0x3F3F_A0FF,
            Self::Znver5 => 0x7_FFFF_FFFF,
        }
    }

    const fn header(self) -> &'static str {
        match self {
            Self::Generic => "",
            Self::X86_64V3 => {
                "EMU-XBOX: emu-xbox.exe needs a CPU with AVX2/FMA/BMI2 (x86-64-v3: Intel Haswell, AMD Ryzen or newer).\r\nMissing: "
            }
            Self::AlderLake => {
                "EMU-XBOX: this build needs an Intel 12th gen (Alder Lake) or newer CPU.\r\nMissing: "
            }
            Self::Znver5 => {
                "EMU-XBOX: this Zen 5 build needs an AVX-512 / Zen 5 CPU.\r\nMissing: "
            }
        }
    }

    const fn footer(self) -> &'static str {
        match self {
            Self::Generic => "",
            Self::X86_64V3 => ".\r\n",
            Self::AlderLake | Self::Znver5 => ".\r\nUse the portable x86-64-v3 build instead.\r\n",
        }
    }
}

const FEATURE_COUNT: usize = 35;

const FEATURE_NAMES: [&str; FEATURE_COUNT] = [
    "avx2",
    "fma",
    "bmi1",
    "bmi2",
    "f16c",
    "lzcnt",
    "movbe",
    "popcnt",
    "avx512f",
    "avx512bw",
    "avx512dq",
    "avx512vl",
    "avx512vnni",
    "avxvnni",
    "avx512vp2intersect",
    "vpclmulqdq",
    "sse3",
    "ssse3",
    "sse4.1",
    "sse4.2",
    "cmpxchg16b",
    "lahfsahf",
    "avx512cd",
    "avx512bf16",
    "gfni",
    "vaes",
    "sha",
    "aes",
    "pclmulqdq",
    "adx",
    "avx512ifma",
    "avx512vbmi",
    "avx512vbmi2",
    "avx512bitalg",
    "avx512vpopcntdq",
];

const NAME_STRIDE: usize = 24;

const fn name_table() -> [u8; NAME_STRIDE * FEATURE_COUNT] {
    let mut table = [0u8; NAME_STRIDE * FEATURE_COUNT];
    let mut i = 0;
    while i < FEATURE_NAMES.len() {
        let name = FEATURE_NAMES[i].as_bytes();
        assert!(name.len() < NAME_STRIDE);
        let mut j = 0;
        while j < name.len() {
            table[i * NAME_STRIDE + j] = name[j];
            j += 1;
        }
        i += 1;
    }
    table
}

const fn nul_terminated<const N: usize>(text: &str) -> [u8; N] {
    let bytes = text.as_bytes();
    assert!(bytes.len() + 1 == N);
    let mut out = [0u8; N];
    let mut i = 0;
    while i < bytes.len() {
        out[i] = bytes[i];
        i += 1;
    }
    out
}

const REQUIRED: RequiredIsa = RequiredIsa::compiled();

static NAME_TABLE: [u8; NAME_STRIDE * FEATURE_COUNT] = name_table();
static HEADER: [u8; REQUIRED.header().len() + 1] = nul_terminated(REQUIRED.header());
static FOOTER: [u8; REQUIRED.footer().len() + 1] = nul_terminated(REQUIRED.footer());

core::arch::global_asm!(
    ".text",
    ".p2align 4",
    ".globl xbox_cpu_guard_probe",
    "xbox_cpu_guard_probe:",
    ".seh_proc xbox_cpu_guard_probe",
    "push rbx",
    ".seh_pushreg rbx",
    ".seh_endprologue",
    "mov r8, rcx",
    "xor eax, eax",
    "xor ecx, ecx",
    "cpuid",
    "mov dword ptr [r8], eax",
    "mov r9d, eax",
    "mov eax, 0x80000000",
    "xor ecx, ecx",
    "cpuid",
    "mov dword ptr [r8 + 4], eax",
    "mov r10d, eax",
    "xor eax, eax",
    "mov dword ptr [r8 + 8], eax",
    "mov dword ptr [r8 + 12], eax",
    "mov dword ptr [r8 + 16], eax",
    "mov dword ptr [r8 + 20], eax",
    "mov dword ptr [r8 + 24], eax",
    "mov dword ptr [r8 + 28], eax",
    "xor r11d, r11d",
    "cmp r9d, 1",
    "jb .Lxbox_cpu_guard_probe_ext",
    "mov eax, 1",
    "xor ecx, ecx",
    "cpuid",
    "mov dword ptr [r8 + 8], ecx",
    "bt ecx, 27",
    "jnc .Lxbox_cpu_guard_probe_leaf7",
    "xor ecx, ecx",
    "xgetbv",
    "shl rdx, 32",
    "mov r11d, eax",
    "or r11, rdx",
    ".Lxbox_cpu_guard_probe_leaf7:",
    "cmp r9d, 7",
    "jb .Lxbox_cpu_guard_probe_ext",
    "mov eax, 7",
    "xor ecx, ecx",
    "cpuid",
    "mov dword ptr [r8 + 12], ebx",
    "mov dword ptr [r8 + 16], ecx",
    "mov dword ptr [r8 + 20], edx",
    "test eax, eax",
    "jz .Lxbox_cpu_guard_probe_ext",
    "mov eax, 7",
    "mov ecx, 1",
    "cpuid",
    "mov dword ptr [r8 + 24], eax",
    ".Lxbox_cpu_guard_probe_ext:",
    "cmp r10d, 0x80000001",
    "jb .Lxbox_cpu_guard_probe_done",
    "mov eax, 0x80000001",
    "xor ecx, ecx",
    "cpuid",
    "mov dword ptr [r8 + 28], ecx",
    ".Lxbox_cpu_guard_probe_done:",
    "mov rax, r11",
    "pop rbx",
    "ret",
    ".seh_endproc",
    "",
    ".p2align 4",
    ".globl xbox_cpu_guard_have_from",
    "xbox_cpu_guard_have_from:",
    "xor eax, eax",
    "bt dword ptr [rcx + 16], 14",
    "adc rax, rax",
    "bt dword ptr [rcx + 16], 12",
    "adc rax, rax",
    "bt dword ptr [rcx + 16], 6",
    "adc rax, rax",
    "bt dword ptr [rcx + 16], 1",
    "adc rax, rax",
    "bt dword ptr [rcx + 12], 21",
    "adc rax, rax",
    "bt dword ptr [rcx + 12], 19",
    "adc rax, rax",
    "bt dword ptr [rcx + 8], 1",
    "adc rax, rax",
    "bt dword ptr [rcx + 8], 25",
    "adc rax, rax",
    "bt dword ptr [rcx + 12], 29",
    "adc rax, rax",
    "bt dword ptr [rcx + 16], 9",
    "adc rax, rax",
    "bt dword ptr [rcx + 16], 8",
    "adc rax, rax",
    "bt dword ptr [rcx + 24], 5",
    "adc rax, rax",
    "bt dword ptr [rcx + 12], 28",
    "adc rax, rax",
    "bt dword ptr [rcx + 28], 0",
    "adc rax, rax",
    "bt dword ptr [rcx + 8], 13",
    "adc rax, rax",
    "bt dword ptr [rcx + 8], 20",
    "adc rax, rax",
    "bt dword ptr [rcx + 8], 19",
    "adc rax, rax",
    "bt dword ptr [rcx + 8], 9",
    "adc rax, rax",
    "bt dword ptr [rcx + 8], 0",
    "adc rax, rax",
    "bt dword ptr [rcx + 16], 10",
    "adc rax, rax",
    "bt dword ptr [rcx + 20], 8",
    "adc rax, rax",
    "bt dword ptr [rcx + 24], 4",
    "adc rax, rax",
    "bt dword ptr [rcx + 16], 11",
    "adc rax, rax",
    "bt dword ptr [rcx + 12], 31",
    "adc rax, rax",
    "bt dword ptr [rcx + 12], 17",
    "adc rax, rax",
    "bt dword ptr [rcx + 12], 30",
    "adc rax, rax",
    "bt dword ptr [rcx + 12], 16",
    "adc rax, rax",
    "bt dword ptr [rcx + 8], 23",
    "adc rax, rax",
    "bt dword ptr [rcx + 8], 22",
    "adc rax, rax",
    "bt dword ptr [rcx + 28], 5",
    "adc rax, rax",
    "bt dword ptr [rcx + 8], 29",
    "adc rax, rax",
    "bt dword ptr [rcx + 12], 8",
    "adc rax, rax",
    "bt dword ptr [rcx + 12], 3",
    "adc rax, rax",
    "bt dword ptr [rcx + 8], 12",
    "adc rax, rax",
    "bt dword ptr [rcx + 12], 5",
    "adc rax, rax",
    "mov r8d, 0x3D3F00EC",
    "mov r9d, dword ptr [rcx + 8]",
    "and r9d, 0x18000000",
    "cmp r9d, 0x18000000",
    "jne .Lxbox_cpu_guard_have_gate",
    "mov r9, rdx",
    "and r9d, 0x6",
    "cmp r9d, 0x6",
    "jne .Lxbox_cpu_guard_have_gate",
    "or r8d, 0x0200A013",
    "mov r9, rdx",
    "and r9d, 0xE6",
    "cmp r9d, 0xE6",
    "jne .Lxbox_cpu_guard_have_gate",
    "mov r9, 0x7C0C05F00",
    "or r8, r9",
    ".Lxbox_cpu_guard_have_gate:",
    "cmp dword ptr [rcx], 7",
    "jae .Lxbox_cpu_guard_have_ext",
    "and r8d, 0x183F00F2",
    ".Lxbox_cpu_guard_have_ext:",
    "cmp dword ptr [rcx + 4], 0x80000001",
    "jae .Lxbox_cpu_guard_have_done",
    "btr r8, 5",
    "btr r8, 21",
    ".Lxbox_cpu_guard_have_done:",
    "and rax, r8",
    "ret",
    "",
    ".p2align 4",
    ".globl xbox_cpu_guard_cat",
    "xbox_cpu_guard_cat:",
    "mov rax, rcx",
    ".Lxbox_cpu_guard_cat_loop:",
    "movzx r8d, byte ptr [rdx]",
    "mov byte ptr [rax], r8b",
    "test r8d, r8d",
    "jz .Lxbox_cpu_guard_cat_done",
    "inc rdx",
    "inc rax",
    "jmp .Lxbox_cpu_guard_cat_loop",
    ".Lxbox_cpu_guard_cat_done:",
    "ret",
    "",
    ".p2align 4",
    ".globl xbox_cpu_guard_names",
    "xbox_cpu_guard_names:",
    "mov rax, rcx",
    "mov r9, rdx",
    "mov r10, r8",
    ".Lxbox_cpu_guard_names_loop:",
    "test r9, r9",
    "jz .Lxbox_cpu_guard_names_done",
    "shr r9, 1",
    "jnc .Lxbox_cpu_guard_names_next",
    "mov rdx, r10",
    ".Lxbox_cpu_guard_names_copy:",
    "movzx r11d, byte ptr [rdx]",
    "test r11d, r11d",
    "jz .Lxbox_cpu_guard_names_sep",
    "mov byte ptr [rax], r11b",
    "inc rdx",
    "inc rax",
    "jmp .Lxbox_cpu_guard_names_copy",
    ".Lxbox_cpu_guard_names_sep:",
    "test r9, r9",
    "jz .Lxbox_cpu_guard_names_done",
    "mov word ptr [rax], 0x202C",
    "add rax, 2",
    ".Lxbox_cpu_guard_names_next:",
    "add r10, {stride}",
    "jmp .Lxbox_cpu_guard_names_loop",
    ".Lxbox_cpu_guard_names_done:",
    "mov byte ptr [rax], 0",
    "ret",
    stride = const NAME_STRIDE,
);

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> isize;
    fn WriteFile(file: isize, buf: *const u8, len: u32, written: *mut u32, overlapped: *mut u8) -> i32;
    fn GetEnvironmentVariableA(name: *const u8, buf: *mut u8, len: u32) -> u32;
    fn ExitProcess(code: u32) -> !;
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxA(owner: isize, text: *const u8, caption: *const u8, kind: u32) -> i32;
}

#[cfg(windows)]
static NO_MESSAGEBOX: [u8; 19] = *b"XBOX_NO_MESSAGEBOX\0";

#[cfg(windows)]
static TITLE: [u8; 27] = *b"EMU-XBOX: incompatible CPU\0";

#[cfg(windows)]
core::arch::global_asm!(
    ".text",
    ".p2align 4",
    ".globl xbox_cpu_guard_entry",
    "xbox_cpu_guard_entry:",
    ".seh_proc xbox_cpu_guard_entry",
    "push rbx",
    ".seh_pushreg rbx",
    "push rsi",
    ".seh_pushreg rsi",
    "push rdi",
    ".seh_pushreg rdi",
    "sub rsp, 0x460",
    ".seh_stackalloc 0x460",
    ".seh_endprologue",
    "lea rcx, [rsp + 48]",
    "call xbox_cpu_guard_probe",
    "mov rdx, rax",
    "lea rcx, [rsp + 48]",
    "call xbox_cpu_guard_have_from",
    "not rax",
    "mov r9, {required}",
    "and rax, r9",
    "jz .Lxbox_cpu_guard_entry_ok",
    "mov rbx, rax",
    "lea rcx, [rsp + 96]",
    "lea rdx, [rip + {header}]",
    "call xbox_cpu_guard_cat",
    "mov rcx, rax",
    "mov rdx, rbx",
    "lea r8, [rip + {names}]",
    "call xbox_cpu_guard_names",
    "mov rcx, rax",
    "lea rdx, [rip + {footer}]",
    "call xbox_cpu_guard_cat",
    "lea rsi, [rsp + 96]",
    "sub rax, rsi",
    "mov edi, eax",
    "mov ecx, 0xFFFFFFF4",
    "call {get_std_handle}",
    "test rax, rax",
    "jz .Lxbox_cpu_guard_entry_box",
    "cmp rax, -1",
    "je .Lxbox_cpu_guard_entry_box",
    "mov rcx, rax",
    "mov rdx, rsi",
    "mov r8d, edi",
    "lea r9, [rsp + 40]",
    "mov qword ptr [rsp + 32], 0",
    "call {write_file}",
    ".Lxbox_cpu_guard_entry_box:",
    "lea rcx, [rip + {no_box}]",
    "xor edx, edx",
    "xor r8d, r8d",
    "call {get_env}",
    "test eax, eax",
    "jnz .Lxbox_cpu_guard_entry_exit",
    "xor ecx, ecx",
    "mov rdx, rsi",
    "lea r8, [rip + {title}]",
    "mov r9d, 0x10",
    "call {message_box}",
    ".Lxbox_cpu_guard_entry_exit:",
    "mov ecx, {exit_code}",
    "call {exit_process}",
    "int3",
    ".Lxbox_cpu_guard_entry_ok:",
    "xor eax, eax",
    "add rsp, 0x460",
    "pop rdi",
    "pop rsi",
    "pop rbx",
    "ret",
    ".seh_endproc",
    required = const REQUIRED.feature_mask(),
    exit_code = const 0x4E4F_4350_u32,
    header = sym HEADER,
    footer = sym FOOTER,
    names = sym NAME_TABLE,
    no_box = sym NO_MESSAGEBOX,
    title = sym TITLE,
    get_std_handle = sym GetStdHandle,
    write_file = sym WriteFile,
    get_env = sym GetEnvironmentVariableA,
    message_box = sym MessageBoxA,
    exit_process = sym ExitProcess,
);

#[cfg(windows)]
unsafe extern "C" {
    fn xbox_cpu_guard_entry() -> i32;
}

#[cfg(windows)]
#[used]
#[unsafe(link_section = ".CRT$XIAA")]
static CPU_GUARD: unsafe extern "C" fn() -> i32 = xbox_cpu_guard_entry;

unsafe extern "win64" {
    fn xbox_cpu_guard_probe(regs: *mut u32) -> u64;
    fn xbox_cpu_guard_have_from(regs: *const u32, xcr0: u64) -> u64;
}

#[allow(dead_code)]
pub(crate) fn current_isa() -> RequiredIsa {
    REQUIRED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_satisfies_compiled_isa() {
        let mut regs = [0u32; 8];
        let xcr0 = unsafe { xbox_cpu_guard_probe(regs.as_mut_ptr()) };
        let have = unsafe { xbox_cpu_guard_have_from(regs.as_ptr(), xcr0) };
        let missing = !have & REQUIRED.feature_mask();
        assert_eq!(missing, 0, "missing ISA bits {missing:#x} for {:?}", REQUIRED);
    }

    #[test]
    fn missing_xsave_bits_clear_avx_and_avx512() {
        let mut regs = [0u32; 8];
        let _ = unsafe { xbox_cpu_guard_probe(regs.as_mut_ptr()) };
        let have_no_xsave = unsafe { xbox_cpu_guard_have_from(regs.as_ptr(), 0) };
        assert_eq!(have_no_xsave & RequiredIsa::X86_64V3.feature_mask() & 0x1, 0);
    }
}

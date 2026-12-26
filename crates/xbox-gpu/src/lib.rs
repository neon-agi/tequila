//! D3D12.X on host D3D12.
//!
//! D3D12.X records commands from code inlined into the title, which writes
//! packets into the command list while its put pointer is below a limit and
//! calls the list's method otherwise. Our lists keep the limits at zero, so
//! every command arrives here as a call, to be run on host D3D12. The
//! title's GPU addresses are CPU addresses (console memory is unified).
//!
//! [`device`] is the device object titles create, [`dxgi`] its adapter side,
//! [`resource`] heaps and resources, [`fence`] fences, [`queue`] command
//! queues, [`list`] command allocators and lists, [`descriptor`]
//! descriptor heaps, [`root`] root signatures, [`query`] query heaps,
//! [`signature`] command signatures, [`pipeline`] pipeline states,
//! [`frame`] frame pacing, [`object`] what all console graphics objects
//! share, [`console`] which console model the title sees. Planned:
//! `present` (swap chain).

mod submitzones;
pub mod framewaits;
#[cfg(feature = "aftermath")]
mod aftermath;
mod allocators;
mod amdgen;
mod compilemem;
mod memguard;
mod ramtrim;
mod mesh_rest;
mod askwhy;
mod texheap;
mod barriers;
mod byteviews;
mod pix;
mod made;
mod heaps;
mod sparse;
pub mod cardmem;
mod hostmem;
mod poolheap;
mod ownedslab;
mod copyheaps;
mod directslab;
mod residency;
pub mod heapfeed;
/// What ends the host's render passes, counted.
#[cfg(feature = "diagnostics")]
mod passes;
pub mod pager;
pub mod pieces;
/// Streamed mip levels on the card, under handles (in the title's memory's place).
pub mod mips;
mod bufobj;
/// The title's freed view slots, held back from its pool while lists in flight can name them.
pub mod slotfree;
/// Diagnostics: what each host descriptor shows, and those that show a destroyed object.
mod shows;
/// Diagnostics: the slots a material's texture-index table names, by what each names.
#[cfg(feature = "diagnostics")]
pub mod tableslots;
pub mod bvh;
pub mod dlss;
pub mod dlssfg;
pub mod ffx;
pub mod fsr;
pub mod xess;
mod fsrfg;
mod xefg;
pub mod capture;
pub mod console;
pub mod antilag;
pub mod copyback;
#[cfg(feature = "diagnostics")]
mod constcheck;
#[cfg(feature = "diagnostics")]
pub mod passrec;
#[cfg(feature = "diagnostics")]
mod copystat;
pub mod descriptor;
pub mod device;
mod draw;
mod perf_flags;
pub mod dxgi;
pub mod fence;
pub mod frame;
mod finals;
pub mod cardzones;
pub mod char_graph;
mod fillclose;
mod formatviews;
mod halves;
pub mod hdr;
pub mod hud_layout;
pub(crate) mod hudless;
mod host;
pub mod nvapi;
mod indirect;
pub mod list;
mod local_shadow;
#[cfg(feature = "diagnostics")]
mod loopreport;
pub mod object;
pub mod overlay;
mod output_mode;
pub mod pipeline;
mod primitive;
pub mod query;
pub mod queue;
mod queues;
pub mod reflex;
pub mod regions;
pub mod resource;
pub mod root;
pub mod rootsize;
mod rt;
pub mod run_info;
#[path = "../../../tools/safeguards.rs"]
pub mod safeguards;
mod sampler;
pub mod shader_cache;
pub mod shader_replace;
pub mod sharpen;
mod memory;
mod shadow;
mod safecopy;
mod staging;
#[cfg(feature = "diagnostics")]
mod nullviews;
#[cfg(feature = "diagnostics")]
mod skinstat;
pub mod signature;
pub mod texevents;
#[cfg(feature = "diagnostics")]
mod pickwatch;
#[cfg(feature = "diagnostics")]
mod texlevels;
mod texture;
mod titleviews;
pub mod planes;
pub mod presentmon;
mod stall;
pub mod streamed;
pub mod tablefill;
mod vmcalls;
mod watch;
pub mod wcheap;
pub mod wcdemand;
#[cfg(feature = "diagnostics")]
mod writers;

pub use host::{
    WindowMessageHandler, alt_enter, ask_borderless, borderless_status, clear_dred_stamp,
    dispatch_presenter_message, is_amd, is_intel, is_nvidia, on_alt_enter, on_every_report,
    on_failure, on_frame_thread, on_presenter_message, on_report, set_borderless,
    set_dred_cache_dir,
};
pub use output_mode::{set_default_present_cap, set_present_size};
pub use hostmem::title_wc_heap;
pub use titleviews::title_memory_view;
/// For the runtime's changes of mapping (`xbox-hle` xmem): `f`, a call
/// that maps (`unmap` false) or takes away (true) a view of title memory,
/// timed with our own memory-map calls in diagnostics builds.
pub fn mapping_call<T>(unmap: bool, f: impl FnOnce() -> T) -> T {
    let _zone = if unmap {
        xbox_tracy::zone!("title memory: unmap a view")
    } else {
        xbox_tracy::zone!("title memory: map a view")
    };
    vmcalls::timed(f, |_| if unmap { vmcalls::Vm::Unmap } else { vmcalls::Vm::Map })
}
/// The runtime's memory-map calls other than mapping a view into a
/// placeholder and taking one away ([`mapping_call`]).
#[derive(Clone, Copy)]
pub enum MappingCall {
    /// Splitting a placeholder around a range before mapping a view there,
    /// or joining the placeholders a range lies over.
    Split,
}
/// For the runtime's other memory-map calls: `f`, a call of kind `kind`,
/// timed with our own memory-map calls in diagnostics builds; `ok` says
/// whether it did what it was asked (a split that failed is counted apart).
pub fn mapping_call_of<T>(kind: MappingCall, f: impl FnOnce() -> T, ok: impl FnOnce(&T) -> bool) -> T {
    let _zone = match kind {
        MappingCall::Split => xbox_tracy::zone!("title memory: split a placeholder"),
    };
    vmcalls::timed(f, |r| match kind {
        MappingCall::Split if ok(r) => vmcalls::Vm::Split,
        MappingCall::Split => vmcalls::Vm::SplitFailed,
    })
}
/// Diagnostics, for the runtime's changes of mapping: counts `n` under
/// `what` (0 scattered mappings, 1 their pages, 2 their runs of addresses
/// that follow one another, 3 pages mapped where they are shown already,
/// 4 placeholder splits not made as the range was known to be one
/// placeholder, 5 of those mappings failing all the same).
pub fn mapping_note(what: usize, n: u64) {
    #[cfg(feature = "diagnostics")]
    vmcalls::mapping_note(what, n);
    #[cfg(not(feature = "diagnostics"))]
    let _ = (what, n);
}
/// Where a change of title memory's mapping comes from ([`mapping_change`]).
#[derive(Clone, Copy)]
pub enum MappingOrigin {
    /// `XMemMapPhysicalPages` called by `XMemMapPhysicalPagesScatter`, page
    /// by page.
    Scatter,
    /// `XMemMapPhysicalPages` called by the title, returning to `at`; the
    /// title's image is at `image` (0 unknown).
    Title { at: usize, image: usize },
}
/// Diagnostics: one change of title memory's mapping from `origin`, mapping
/// (`map`) or clearing `pages` pages.
pub fn mapping_change(origin: MappingOrigin, map: bool, pages: u64) {
    #[cfg(feature = "diagnostics")]
    vmcalls::mapping_change(origin, map, pages);
    #[cfg(not(feature = "diagnostics"))]
    let _ = (origin, map, pages);
}
pub use watch::{
    ViewShort, kernel_write_begins, kernel_wrote, title_memory_reading, title_memory_remapped,
    title_memory_remapping,
    title_memory_view_again, title_memory_view_call, title_memory_view_cut, title_memory_view_short,
};

/// Maximum safe output resolution derived from the active host adapter's
/// memory tier (returns `None` before the host device is initialized).
pub fn max_safe_resolution() -> Option<safeguards::ResolutionTier> {
    let h = host::host_if_ready()?;
    let ded_mb = h.adapter_memory() >> 20;
    let os_mb = host::os_memory_bytes().map_or(0, |(t, _)| t >> 20);
    let total_uma = if h.is_uma() { ded_mb.saturating_add(os_mb) } else { 0 };
    let vram = safeguards::VramTier::detect(h.is_uma(), ded_mb, total_uma);
    Some(safeguards::max_resolution_for(vram, total_uma))
}

/// Compile-time build tag (`vX.Y.Z` from `XBOX_VERSION`), falling back to
/// the crate's `CARGO_PKG_VERSION`.
pub const fn build_version() -> &'static str {
    match option_env!("XBOX_VERSION") {
        Some(v) => v,
        None => env!("CARGO_PKG_VERSION"),
    }
}

/// Clean project + version string for window captions (e.g. `"EMU-XBOX v2.13.0"`),
/// never mentioning any title/game name.
pub fn window_title() -> &'static str {
    static TITLE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TITLE.get_or_init(|| {
        let raw = option_env!("XBOX_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")).trim();
        let no_dirty = raw.strip_suffix("-dirty").unwrap_or(raw);
        let tag = match no_dirty.rfind("-g") {
            Some(g_pos) => match no_dirty[..g_pos].rfind('-') {
                Some(dash) if no_dirty[dash + 1..g_pos].chars().all(|c| c.is_ascii_digit()) => &no_dirty[..dash],
                _ => no_dirty,
            },
            None => no_dirty,
        };
        if tag.is_empty() || tag.eq_ignore_ascii_case("source") {
            format!("EMU-XBOX v{}", env!("CARGO_PKG_VERSION"))
        } else if tag.starts_with('v') || tag.starts_with('V') {
            format!("EMU-XBOX {tag}")
        } else {
            format!("EMU-XBOX v{tag}")
        }
    })
}

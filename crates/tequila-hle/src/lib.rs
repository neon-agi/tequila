//! Our implementation of the Xbox system API surface.
//!
//! A title imports from three kinds of DLLs, and each gets its own policy:
//!
//! | kind | examples | handled by |
//! |------|----------|------------|
//! | Windows API sets the console shares with PC | `api-ms-win-core-synch-*`, `ws2_32.dll` | host pass-through, overridden here where console behaviour differs (paths, memory) |
//! | console-only system APIs | `xgameruntime.dll`, `xmem.dll`, `d3d12_xs.dll` | implemented here, in [`modules`] |
//! | anything else | | an unimplemented-import stub from the loader |
//!
//! Resolution order for every import: an implementation in [`modules`],
//! then the host if [`HostPolicy`] allows that DLL, then `Missing`.

/// Asserts a struct's size and field offsets against the Xbox console ABI.
#[cfg(test)]
macro_rules! assert_layout {
    ($t:ty, $size:expr, { $($field:ident: $offset:expr),* $(,)? }) => {{
        assert_eq!(::core::mem::size_of::<$t>(), $size, "size of {}", stringify!($t));
        $(
            assert_eq!(
                ::core::mem::offset_of!($t, $field),
                $offset,
                "{}.{}",
                stringify!($t),
                stringify!($field)
            );
        )*
    }};
}

pub mod firstperson;
mod host;
pub mod inputnames;
pub mod mapmouse;
pub mod modules;
pub mod mousehook;
mod registry;
pub mod rainrange;
pub mod run_menu;
pub mod runtime;
pub mod settings;
pub mod vehicle;

pub use host::HostPolicy;
pub use registry::{HleExport, HleModule, registry};
pub use tequila_gpu::bvh;
pub use tequila_gpu::cardmem;
pub use tequila_gpu::cardzones;
pub use tequila_gpu::dlss;
pub use tequila_gpu::dlssfg;
pub use tequila_gpu::ffx;
pub use tequila_gpu::fsr;
pub use tequila_gpu::xess;
pub use tequila_gpu::sharpen;
pub use tequila_gpu::console;
pub use tequila_gpu::copyback;
pub use tequila_gpu::descriptor::translate_as_host;
pub use tequila_gpu::reflex;
pub use tequila_gpu::antilag;
pub use modules::xmem::alias_pool_pages;
pub use tequila_gpu::title_wc_heap;
pub use tequila_gpu::wcdemand;
pub use tequila_gpu::descriptor::view_slot_freed;
pub use tequila_gpu::descriptor::view_slot_freeing;
pub use tequila_gpu::heapfeed;
pub use tequila_gpu::mips;
pub use tequila_gpu::overlay;
pub use tequila_gpu::safeguards;
pub use tequila_gpu::slotfree;
#[cfg(feature = "diagnostics")]
pub use tequila_gpu::tableslots;
pub use tequila_gpu::rootsize;
pub use tequila_gpu::run_info;
pub use tequila_gpu::pager;
pub use tequila_gpu::presentmon;
pub use tequila_gpu::pieces;
pub use tequila_gpu::streamed;
pub use tequila_gpu::tablefill;
pub use tequila_gpu::texevents;
pub use tequila_gpu::wcheap;

use tequila_loader::{ImportResolver, Provenance, Resolution};
use tequila_pe::ImportSymbol;

/// Resolves a title's imports against our runtime and the host.
#[derive(Debug, Default)]
pub struct HleResolver {
    pub host: HostPolicy,
}

impl HleResolver {
    pub fn new(host: HostPolicy) -> Self {
        HleResolver { host }
    }

    /// Where an import would come from, without binding anything.
    pub fn classify(&self, dll: &str, symbol: &ImportSymbol) -> Option<Provenance> {
        match self.resolve(dll, symbol) {
            Resolution::Found { provenance, .. } => Some(provenance),
            Resolution::Missing => None,
        }
    }
}

impl ImportResolver for HleResolver {
    fn resolve(&self, dll: &str, symbol: &ImportSymbol) -> Resolution {
        // Ordinal imports look up `#n`.
        if let Some(address) = registry::lookup(dll, &symbol.to_string()) {
            return Resolution::Found {
                address,
                provenance: Provenance::Hle,
            };
        }
        match self.host.resolve(dll, symbol) {
            Some(address) => Resolution::Found {
                address,
                provenance: Provenance::Host,
            },
            None => Resolution::Missing,
        }
    }
}

/// A hook's after stub (`mapmouse`, `vehicle`, `mousehook`) ran on a thread
/// with no call of the hooked function pending: the return address it would
/// put back is lost, so the title cannot go on.
pub(crate) fn hook_return_lost(hook: &str) -> ! {
    let text = format!(
        "TEQUILA: {hook} returned on thread {} with no call of it pending (its return address is lost); ending",
        std::thread::current().name().unwrap_or("?")
    );
    tracing::error!("{text}");
    tequila_loader::log_crash(&text);
    std::process::abort();
}

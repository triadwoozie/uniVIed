//! Pressure-gated purge of mimalloc's arenas.
//!
//! Ported from the pre-vodka `victory-gpu` crate's `port_heap::collect`
//! (commit f4dbda3a): once the layer has let go of host memory, mimalloc
//! keeps the freed pages in its arenas until a deferred purge gets to them,
//! and the host's commit charge stays high in the meantime. On a 16 GiB
//! unified pool the title's next allocation then waits on swap. A collect
//! hands the pages back now instead.
//!
//! Only [`crate::host::sweep`] calls it, and only while the card's use is
//! over its target or its budget is tight, so a machine with headroom never
//! pays for it.

// Pull the mimalloc crate (and its native library) onto every link line,
// including test binaries that do not install it as a global allocator.
#[cfg(windows)]
use mimalloc as _;

/// Collects mimalloc's arenas now. `force` also purges the pages the
/// deferred purge would keep back.
pub(crate) fn collect(force: bool) {
    #[cfg(windows)]
    // SAFETY: `mi_collect` is exported by the mimalloc library the binary
    // links (the `mimalloc` dependency below); it takes one `bool` and
    // returns nothing.
    unsafe {
        mi_collect(force)
    }
    #[cfg(not(windows))]
    let _ = force;
}

#[cfg(windows)]
unsafe extern "C" {
    /// `void mi_collect(bool force)` (mimalloc v3).
    ///
    /// `libmimalloc-sys` declares it only behind its `extended` feature, so
    /// the binary binds it by name, as `apps/larp` does for
    /// `mi_option_set_default`.
    fn mi_collect(force: bool);
}

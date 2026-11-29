//! Pesto drawing engine.

pub mod brush;
pub mod geom;
pub mod gpu;
pub mod input;
pub mod pressure;
pub mod stroke;

/// Engine version, reported to the UI.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Helpers for tests and tools (headless GPU).
#[doc(hidden)]
pub mod test_support {
    use crate::gpu::GpuContext;
    use std::sync::OnceLock;

    /// A shared headless GPU context (falls back to a software adapter).
    pub fn gpu() -> &'static GpuContext {
        static GPU: OnceLock<GpuContext> = OnceLock::new();
        GPU.get_or_init(|| pollster::block_on(GpuContext::headless()).expect("no GPU adapter, not even a fallback"))
    }
}

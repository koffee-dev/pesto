//! Owns the wgpu device and queue.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum GpuError {
    #[error("no suitable GPU adapter: {0}")]
    Adapter(#[from] wgpu::RequestAdapterError),
    #[error("device request failed: {0}")]
    Device(#[from] wgpu::RequestDeviceError),
}

pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// Backends Pesto runs on: Vulkan (Android), DX12 (Windows), GLES fallback.
pub fn backends() -> wgpu::Backends {
    wgpu::Backends::VULKAN | wgpu::Backends::DX12 | wgpu::Backends::GL
}

pub fn new_instance() -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    // `WGPU_BACKEND` (e.g. "gl") overrides the choice; the Android app sets it on emulators, whose
    // software Vulkan cannot present to a window.
    desc.backends = wgpu::Backends::from_env().unwrap_or_else(backends);
    wgpu::Instance::new(desc)
}

impl GpuContext {
    /// Context without a window; uses a software adapter if no GPU is available.
    pub async fn headless() -> Result<Self, GpuError> {
        let instance = new_instance();
        let mut opts = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        };
        let adapter = match instance.request_adapter(&opts).await {
            Ok(a) => a,
            Err(_) => {
                opts.force_fallback_adapter = true;
                instance.request_adapter(&opts).await?
            }
        };
        Self::from_adapter(instance, adapter).await
    }

    pub async fn from_adapter(instance: wgpu::Instance, adapter: wgpu::Adapter) -> Result<Self, GpuError> {
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("pesto"),
                required_limits: adapter.limits(),
                ..Default::default()
            })
            .await?;
        Ok(Self { instance, adapter, device, queue })
    }

    /// Blocks until all submitted GPU work has finished.
    pub fn wait_idle(&self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }
}

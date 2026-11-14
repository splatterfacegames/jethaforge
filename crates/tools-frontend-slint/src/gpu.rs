//! The wgpu 30 device shared by Slint, the viewports and the application.
//!
//! The host creates the instance, adapter, device and queue itself and hands
//! them to Slint with `BackendSelector::require_wgpu_30(WGPUConfiguration::Manual)`,
//! so Slint, the viewports and the app's own GPU work (Atelier's
//! `GpuContext`) all submit to one queue and can share buffers and textures.
//! The device is created with the adapter's full limits: Slint's `Automatic`
//! configuration asks only for WebGL2-level limits.

use std::fmt;

pub use slint::wgpu_30::wgpu;

/// The shared wgpu objects. Cloning is cheap (wgpu handles are reference counted).
#[derive(Clone, Debug)]
pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

#[derive(Debug)]
pub enum GpuError {
    NoAdapter(String),
    Device(String),
    Backend(String),
}

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAdapter(message) => write!(f, "No suitable GPU adapter: {message}"),
            Self::Device(message) => write!(f, "Could not create the GPU device: {message}"),
            Self::Backend(message) => write!(f, "Could not select the Slint wgpu backend: {message}"),
        }
    }
}

impl std::error::Error for GpuError {}

/// Options for [`GpuContext::new`].
#[derive(Clone, Debug)]
pub struct GpuOptions {
    pub backends: wgpu::Backends,
    pub power_preference: wgpu::PowerPreference,
    /// Features the application needs on top of what the viewports use.
    pub required_features: wgpu::Features,
    /// Limits to request. `None` requests everything the adapter offers.
    pub required_limits: Option<wgpu::Limits>,
    pub label: Option<&'static str>,
}

impl Default for GpuOptions {
    fn default() -> Self {
        Self {
            backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
            power_preference: wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance),
            required_features: wgpu::Features::empty(),
            required_limits: None,
            label: Some("tools-frontend-slint"),
        }
    }
}

impl GpuContext {
    /// Creates the instance, picks a hardware adapter and opens a device with
    /// its full limits.
    pub fn new(options: &GpuOptions) -> Result<Self, GpuError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: options.backends,
            flags: wgpu::InstanceFlags::from_build_config().with_env(),
            backend_options: wgpu::BackendOptions::from_env_or_default(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
            display: None,
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: options.power_preference,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .map_err(|error| GpuError::NoAdapter(error.to_string()))?;
        let limits = options.required_limits.clone().unwrap_or_else(|| adapter.limits());
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: options.label,
            required_features: options.required_features,
            required_limits: limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| GpuError::Device(error.to_string()))?;
        Ok(Self { instance, adapter, device, queue })
    }

    /// Makes Slint render with this device (call before creating windows).
    pub fn select_slint_backend(&self) -> Result<(), GpuError> {
        slint::BackendSelector::new()
            .require_wgpu_30(slint::wgpu_30::WGPUConfiguration::Manual {
                instance: self.instance.clone(),
                adapter: self.adapter.clone(),
                device: self.device.clone(),
                queue: self.queue.clone(),
            })
            .select()
            .map_err(|error| GpuError::Backend(error.to_string()))
    }

    /// Adapter name and backend, for diagnostics.
    pub fn describe(&self) -> String {
        let info = self.adapter.get_info();
        format!("{} ({:?}, {})", info.name, info.backend, info.driver)
    }
}

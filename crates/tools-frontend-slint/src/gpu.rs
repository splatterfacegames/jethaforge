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
    /// The adapter can't serve what was required: the missing features and
    /// each limit as `(name, required, available)`.
    Unsupported {
        missing_features: wgpu::Features,
        limits: Vec<(&'static str, u64, u64)>,
    },
}

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAdapter(message) => write!(f, "No suitable GPU adapter: {message}"),
            Self::Device(message) => write!(f, "Could not create the GPU device: {message}"),
            Self::Backend(message) => {
                write!(f, "Could not select the Slint wgpu backend: {message}")
            }
            Self::Unsupported {
                missing_features,
                limits,
            } => {
                write!(f, "The GPU can't provide what is required:")?;
                if !missing_features.is_empty() {
                    write!(f, " features {missing_features:?}")?;
                }
                for (name, required, available) in limits {
                    write!(f, " {name} {required} (has {available})")?;
                }
                Ok(())
            }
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
            power_preference: wgpu::PowerPreference::from_env()
                .unwrap_or(wgpu::PowerPreference::HighPerformance),
            required_features: wgpu::Features::empty(),
            required_limits: None,
            label: Some("tools-frontend-slint"),
        }
    }
}

impl GpuContext {
    /// Wraps objects the application created itself (Atelier builds its device
    /// from its engines' requirements). They must come from one instance.
    pub fn from_parts(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Self {
        Self {
            instance,
            adapter,
            device,
            queue,
        }
    }

    /// What `adapter` lacks of `features` and `limits` (`None` when it can
    /// serve them), for reporting engines a machine can't run.
    pub fn shortfall(
        adapter: &wgpu::Adapter,
        features: wgpu::Features,
        limits: &wgpu::Limits,
    ) -> Option<GpuError> {
        let missing_features = features - adapter.features();
        let mut missing_limits = Vec::new();
        limits.check_limits_with_fail_fn(&adapter.limits(), false, |name, required, available| {
            missing_limits.push((name, required, available))
        });
        (!missing_features.is_empty() || !missing_limits.is_empty()).then_some(
            GpuError::Unsupported {
                missing_features,
                limits: missing_limits,
            },
        )
    }

    /// Like [`GpuContext::new`], but requests exactly `features` and
    /// `limits` (for example the union of every engine's requirements) and
    /// fails with [`GpuError::Unsupported`] naming what the adapter lacks.
    pub fn with_requirements(
        options: &GpuOptions,
        features: wgpu::Features,
        limits: wgpu::Limits,
    ) -> Result<Self, GpuError> {
        let mut options = options.clone();
        options.required_features |= features;
        options.required_limits = Some(limits);
        Self::new(&options)
    }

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
        let limits = options
            .required_limits
            .clone()
            .unwrap_or_else(|| adapter.limits());
        if let Some(shortfall) = Self::shortfall(&adapter, options.required_features, &limits) {
            return Err(shortfall);
        }
        let optional_features = adapter.features() & wgpu::Features::POLYGON_MODE_LINE;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: options.label,
            required_features: options.required_features | optional_features,
            required_limits: limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|error| GpuError::Device(error.to_string()))?;
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_what_the_adapter_cannot_serve_and_wraps_an_apps_device() {
        let gpu = match GpuContext::new(&GpuOptions::default()) {
            Ok(gpu) => gpu,
            Err(error) => return eprintln!("skipping GPU test: {error}"),
        };
        assert!(
            GpuContext::shortfall(&gpu.adapter, wgpu::Features::empty(), &gpu.adapter.limits())
                .is_none()
        );
        let mut limits = gpu.adapter.limits();
        limits.max_bind_groups = limits.max_bind_groups.saturating_add(1000);
        let Some(GpuError::Unsupported {
            limits: missing, ..
        }) = GpuContext::shortfall(&gpu.adapter, wgpu::Features::empty(), &limits)
        else {
            panic!("expected a shortfall")
        };
        assert!(
            missing
                .iter()
                .any(|(name, _, _)| *name == "max_bind_groups"),
            "{missing:?}"
        );
        let error =
            GpuContext::with_requirements(&GpuOptions::default(), wgpu::Features::empty(), limits)
                .unwrap_err();
        assert!(error.to_string().contains("max_bind_groups"), "{error}");
        // An app that built its own device hands it over unchanged.
        let shared = GpuContext::from_parts(
            gpu.instance.clone(),
            gpu.adapter.clone(),
            gpu.device.clone(),
            gpu.queue.clone(),
        );
        assert_eq!(shared.device, gpu.device);
    }
}

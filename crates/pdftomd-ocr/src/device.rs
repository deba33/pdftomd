//! Choosing where models run: a DirectX 12 GPU through DirectML when one is
//! present and allowed, otherwise the CPU.

use std::sync::OnceLock;

/// The user's preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Acceleration {
    /// Use the GPU when one is available, else the CPU.
    #[default]
    Auto,
    /// Always use the CPU.
    CpuOnly,
}

/// Where a model actually runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    Cpu,
    Gpu,
}

/// The name of the high-performance GPU DirectML would pick, if any.
/// Software adapters (Microsoft Basic Render Driver) don't count.
pub fn gpu_name() -> Option<&'static str> {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    NAME.get_or_init(detect_gpu).as_deref()
}

#[cfg(windows)]
fn detect_gpu() -> Option<String> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1,
        IDXGIFactory6,
    };

    // SAFETY: plain DXGI enumeration; every COM object is released on drop.
    unsafe {
        let factory: IDXGIFactory6 = CreateDXGIFactory1().ok()?;
        for index in 0.. {
            let Ok(adapter) =
                factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(index, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
            else {
                break;
            };
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..len]).trim().to_string();
            if !name.is_empty() && !name.contains("Basic Render") {
                return Some(name);
            }
        }
        None
    }
}

#[cfg(not(windows))]
fn detect_gpu() -> Option<String> {
    None
}

/// Whether a session should try the GPU first.
pub fn wants_gpu(acceleration: Acceleration) -> bool {
    acceleration == Acceleration::Auto && gpu_name().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_only_never_wants_the_gpu() {
        assert!(!wants_gpu(Acceleration::CpuOnly));
        // Auto follows the hardware; either answer is valid here.
        assert_eq!(wants_gpu(Acceleration::Auto), gpu_name().is_some());
    }

    #[test]
    fn detection_is_stable() {
        assert_eq!(gpu_name(), gpu_name());
        if let Some(name) = gpu_name() {
            println!("GPU: {name}");
            assert!(!name.is_empty());
        }
    }
}

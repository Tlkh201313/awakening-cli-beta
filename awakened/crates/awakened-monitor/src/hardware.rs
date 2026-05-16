use serde::{Deserialize, Serialize};
use std::process::Command;
use sysinfo::System;
use tracing::debug;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Apple,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GpuBackend {
    Cuda,
    Rocm,
    Metal,
    DirectML,
    Vulkan,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuInfo {
    pub name: String,
    pub vendor: GpuVendor,
    pub memory_gb: Option<f64>,
    pub backend: GpuBackend,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareProfile {
    pub cpu_name: String,
    pub cpu_physical_cores: usize,
    pub cpu_logical_cores: usize,
    pub total_memory_gb: f64,
    pub gpus: Vec<GpuInfo>,
    pub os_name: String,
    pub arch: String,
}

impl HardwareProfile {
    pub fn detect() -> Self {
        let start = std::time::Instant::now();
        let mut system = System::new_all();
        system.refresh_all();

        let cpu_name = System::cpu_arch().to_string();
        let cpu_physical_cores = system.physical_core_count().unwrap_or_else(num_cpus::get);
        let cpu_logical_cores = num_cpus::get();
        let total_memory_gb = system.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);

        let os_name = format!(
            "{} {}",
            System::name().unwrap_or_default(),
            System::os_version().unwrap_or_default()
        );
        let arch = std::env::consts::ARCH.to_string();

        let gpus = detect_gpus();

        let elapsed = start.elapsed();
        debug!("HardwareProfile::detect() completed in {:?}", elapsed);

        HardwareProfile {
            cpu_name,
            cpu_physical_cores,
            cpu_logical_cores,
            total_memory_gb,
            gpus,
            os_name,
            arch,
        }
    }
}

fn detect_gpus() -> Vec<GpuInfo> {
    let mut gpus = Vec::new();

    if cfg!(target_os = "macos") {
        if let Some(gpu) = detect_apple_gpu() {
            gpus.push(gpu);
        }
    } else if cfg!(target_os = "windows") {
        if let Some(gpu) = detect_nvidia_smi() {
            gpus.push(gpu);
        }
        if let Some(gpu) = detect_windows_basic() {
            gpus.push(gpu);
        }
    } else if cfg!(target_os = "linux") {
        if let Some(gpu) = detect_nvidia_smi() {
            gpus.push(gpu);
        }
        if let Some(gpu) = detect_linux_drm() {
            gpus.push(gpu);
        }
    }

    if gpus.is_empty() {
        debug!("No GPU detected, falling back to Unknown");
        gpus.push(GpuInfo {
            name: "Unknown GPU".to_string(),
            vendor: GpuVendor::Unknown,
            memory_gb: None,
            backend: GpuBackend::None,
        });
    }

    gpus
}

fn detect_nvidia_smi() -> Option<GpuInfo> {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,uuid",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let output_str = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = output_str.lines().collect();

    if lines.is_empty() {
        return None;
    }

    let parts: Vec<&str> = lines[0].split(',').map(|s| s.trim()).collect();
    if parts.len() < 2 {
        return None;
    }

    let name = parts[0].to_string();
    let memory_gb: Option<f64> = parts[1].parse::<f64>().ok().map(|mb| mb / 1024.0);

    debug!("Detected NVIDIA GPU via nvidia-smi: {}", name);

    Some(GpuInfo {
        name,
        vendor: GpuVendor::Nvidia,
        memory_gb,
        backend: GpuBackend::Cuda,
    })
}

fn detect_windows_basic() -> Option<GpuInfo> {
    let output = Command::new("wmic")
        .args(["path", "Win32_VideoController", "get", "Name,AdapterRAM"])
        .output()
        .ok()?;

    let output_str = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = output_str.lines().collect();

    if lines.len() < 2 {
        return None;
    }

    let name_line = lines[1].trim();
    if name_line.is_empty() {
        return None;
    }

    let name = name_line.to_string();
    let vendor = classify_vendor(&name);
    let memory_gb = lines
        .get(2)
        .and_then(|l| l.trim().parse::<u64>().ok())
        .map(|bytes| bytes as f64 / (1024.0 * 1024.0 * 1024.0));

    debug!("Detected GPU via wmic: {}", name);

    Some(GpuInfo {
        name,
        vendor,
        memory_gb,
        backend: GpuBackend::DirectML,
    })
}

fn detect_linux_drm() -> Option<GpuInfo> {
    let entries = std::fs::read_dir("/sys/class/drm").ok()?;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let dir_name = path.file_name()?.to_string_lossy().to_string();
        if !dir_name.starts_with("card") || dir_name.contains("-") {
            continue;
        }

        let name_path = path.join("device/vendor");
        if let Ok(vendor_id) = std::fs::read_to_string(&name_path) {
            let vendor_id = vendor_id.trim();
            let vendor = match vendor_id {
                "0x10de" => GpuVendor::Nvidia,
                "0x1002" => GpuVendor::Amd,
                "0x8086" => GpuVendor::Intel,
                _ => GpuVendor::Unknown,
            };

            let name = std::fs::read_to_string(path.join("device/device"))
                .unwrap_or_else(|_| "Unknown GPU".to_string());

            let backend = match vendor {
                GpuVendor::Nvidia => GpuBackend::Cuda,
                GpuVendor::Amd => GpuBackend::Rocm,
                GpuVendor::Intel => GpuBackend::Vulkan,
                _ => GpuBackend::Vulkan,
            };

            debug!("Detected GPU via DRM: {} (vendor: {:?})", name, vendor);

            return Some(GpuInfo {
                name,
                vendor,
                memory_gb: None,
                backend,
            });
        }
    }

    None
}

fn detect_apple_gpu() -> Option<GpuInfo> {
    let output = Command::new("sysctl")
        .args(["-n", "machdep.cpu.brand_string"])
        .output()
        .ok()?;

    let cpu_brand = String::from_utf8_lossy(&output.stdout);
    let is_apple_silicon = cpu_brand.to_lowercase().contains("apple");

    if is_apple_silicon {
        debug!("Detected Apple Silicon GPU");
        Some(GpuInfo {
            name: "Apple Silicon GPU".to_string(),
            vendor: GpuVendor::Apple,
            memory_gb: None,
            backend: GpuBackend::Metal,
        })
    } else {
        None
    }
}

fn classify_vendor(name: &str) -> GpuVendor {
    let lower = name.to_lowercase();
    if lower.contains("nvidia") || lower.contains("geforce") || lower.contains("quadro") {
        GpuVendor::Nvidia
    } else if lower.contains("amd") || lower.contains("radeon") {
        GpuVendor::Amd
    } else if lower.contains("intel") || lower.contains("uhd") || lower.contains("iris") {
        GpuVendor::Intel
    } else {
        GpuVendor::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gpu_vendor_debug() {
        assert_eq!(format!("{:?}", GpuVendor::Nvidia), "Nvidia");
        assert_eq!(format!("{:?}", GpuVendor::Amd), "Amd");
        assert_eq!(format!("{:?}", GpuVendor::Apple), "Apple");
        assert_eq!(format!("{:?}", GpuVendor::Intel), "Intel");
        assert_eq!(format!("{:?}", GpuVendor::Unknown), "Unknown");
    }

    #[test]
    fn test_gpu_backend_debug() {
        assert_eq!(format!("{:?}", GpuBackend::Cuda), "Cuda");
        assert_eq!(format!("{:?}", GpuBackend::Metal), "Metal");
        assert_eq!(format!("{:?}", GpuBackend::None), "None");
        assert_eq!(format!("{:?}", GpuBackend::Rocm), "Rocm");
        assert_eq!(format!("{:?}", GpuBackend::DirectML), "DirectML");
        assert_eq!(format!("{:?}", GpuBackend::Vulkan), "Vulkan");
    }

    #[test]
    fn test_classify_vendor_nvidia() {
        assert!(matches!(
            classify_vendor("NVIDIA GeForce RTX 4090"),
            GpuVendor::Nvidia
        ));
        assert!(matches!(
            classify_vendor("Geforce GTX 1080"),
            GpuVendor::Nvidia
        ));
        assert!(matches!(
            classify_vendor("Quadro RTX 5000"),
            GpuVendor::Nvidia
        ));
    }

    #[test]
    fn test_classify_vendor_amd() {
        assert!(matches!(
            classify_vendor("AMD Radeon RX 7900 XTX"),
            GpuVendor::Amd
        ));
        assert!(matches!(
            classify_vendor("Radeon Pro W6800"),
            GpuVendor::Amd
        ));
    }

    #[test]
    fn test_classify_vendor_intel() {
        assert!(matches!(
            classify_vendor("Intel UHD Graphics 630"),
            GpuVendor::Intel
        ));
        assert!(matches!(classify_vendor("Intel Iris Xe"), GpuVendor::Intel));
    }

    #[test]
    fn test_classify_vendor_unknown() {
        assert!(matches!(
            classify_vendor("Microsoft Basic Display Adapter"),
            GpuVendor::Unknown
        ));
    }

    #[test]
    fn test_hardware_profile_detect() {
        let profile = HardwareProfile::detect();
        assert!(!profile.cpu_name.is_empty());
        assert!(profile.cpu_physical_cores > 0);
        assert!(profile.cpu_logical_cores > 0);
        assert!(profile.total_memory_gb > 0.0);
        assert!(!profile.os_name.is_empty());
        assert!(!profile.arch.is_empty());
    }

    #[test]
    fn test_gpu_info_defaults() {
        let gpu = GpuInfo {
            name: "Test GPU".to_string(),
            vendor: GpuVendor::Unknown,
            memory_gb: None,
            backend: GpuBackend::None,
        };
        assert_eq!(gpu.name, "Test GPU");
        assert!(gpu.memory_gb.is_none());
    }
}

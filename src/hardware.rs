#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareProfile {
    Eco,
    Balanced,
}

impl HardwareProfile {
    pub fn detect() -> Self {
        if let Ok(profile) = std::env::var("AEGIS_PROFILE") {
            return match profile.to_ascii_lowercase().as_str() {
                "eco" => Self::Eco,
                "balanced" => Self::Balanced,
                _ => Self::detect_hardware(),
            };
        }
        Self::detect_hardware()
    }

    fn detect_hardware() -> Self {
        let cpu_info = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let cpu_info = cpu_info.to_ascii_lowercase();
        let old_amd = cpu_info.contains("a6-7310")
            || cpu_info.contains("kaveri")
            || cpu_info.contains("r4 graphics")
            || cpu_info.contains("amd a6-");
        let memory_kb = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|info| {
                info.lines().find_map(|line| {
                    let mut fields = line.split_whitespace();
                    if fields.next() == Some("MemTotal:") {
                        fields.next()?.parse::<u64>().ok()
                    } else {
                        None
                    }
                })
            })
            .unwrap_or(u64::MAX);
        let low_memory = memory_kb < 4 * 1024 * 1024;
        let few_cpus = std::thread::available_parallelism()
            .map(|count| count.get() <= 2)
            .unwrap_or(false);

        if old_amd || low_memory || few_cpus {
            Self::Eco
        } else {
            Self::Balanced
        }
    }

    pub fn poll_timeout_ms(self) -> i32 {
        match self {
            Self::Eco => 1000,
            Self::Balanced => 250,
        }
    }

    pub fn max_retired_buffers(self) -> usize {
        match self {
            Self::Eco => 4,
            Self::Balanced => 8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HardwareProfile;

    #[test]
    fn eco_profile_is_more_conservative() {
        assert!(
            HardwareProfile::Eco.poll_timeout_ms() > HardwareProfile::Balanced.poll_timeout_ms()
        );
        assert!(
            HardwareProfile::Eco.max_retired_buffers()
                < HardwareProfile::Balanced.max_retired_buffers()
        );
    }
}

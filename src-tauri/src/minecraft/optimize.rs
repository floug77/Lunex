
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Balanced,
    Aggressive,
    None,
}

impl Preset {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_lowercase().as_str() {
            "aggressive" | "aikar" | "max" | "maximum" => Preset::Aggressive,
            "none" | "off" | "disabled" => Preset::None,
            _ => Preset::Balanced,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Preset::Balanced => "balanced",
            Preset::Aggressive => "aggressive",
            Preset::None => "none",
        }
    }
}

pub fn preset_ids() -> [&'static str; 3] {
    [Preset::Balanced.id(), Preset::Aggressive.id(), Preset::None.id()]
}

pub fn preset_args(preset: &str, memory_max_mb: u32) -> Vec<String> {
    match Preset::parse(preset) {
        Preset::None => Vec::new(),
        Preset::Aggressive => aggressive_args(memory_max_mb),
        Preset::Balanced => balanced_args(memory_max_mb),
    }
}

fn heap_region(memory_max_mb: u32) -> &'static str {
    if memory_max_mb >= 8192 {
        "16M"
    } else {
        "8M"
    }
}

fn balanced_args(memory_max_mb: u32) -> Vec<String> {
    let region = heap_region(memory_max_mb);
    [
        "-XX:+UseG1GC",
        "-XX:+ParallelRefProcEnabled",
        "-XX:MaxGCPauseMillis=200",
        "-XX:+UnlockExperimentalVMOptions",
        "-XX:+DisableExplicitGC",
        "-XX:+PerfDisableSharedMem",
        "-XX:G1ReservePercent=20",
        "-XX:InitiatingHeapOccupancyPercent=20",
        "-XX:MaxTenuringThreshold=2",
        "-Dfile.encoding=UTF-8",
    ]
    .into_iter()
    .map(str::to_string)
    .chain(std::iter::once(format!("-XX:G1HeapRegionSize={region}")))
    .collect()
}

fn aggressive_args(memory_max_mb: u32) -> Vec<String> {
    let region = heap_region(memory_max_mb);
    [
        "-XX:+UseG1GC",
        "-XX:+ParallelRefProcEnabled",
        "-XX:MaxGCPauseMillis=200",
        "-XX:+UnlockExperimentalVMOptions",
        "-XX:+DisableExplicitGC",
        "-XX:+AlwaysPreTouch",
        "-XX:G1NewSizePercent=30",
        "-XX:G1MaxNewSizePercent=40",
        "-XX:G1ReservePercent=20",
        "-XX:G1HeapWastePercent=5",
        "-XX:G1MixedGCCountTarget=4",
        "-XX:InitiatingHeapOccupancyPercent=15",
        "-XX:G1MixedGCLiveThresholdPercent=90",
        "-XX:G1RSetUpdatingPauseTimePercent=5",
        "-XX:SurvivorRatio=32",
        "-XX:+PerfDisableSharedMem",
        "-XX:MaxTenuringThreshold=1",
        "-XX:+UseStringDeduplication",
        "-Dfile.encoding=UTF-8",
    ]
    .into_iter()
    .map(str::to_string)
    .chain(std::iter::once(format!("-XX:G1HeapRegionSize={region}")))
    .collect()
}

pub fn recommended_mods(loader: &str) -> &'static [&'static str] {
    match loader {
        "fabric" | "quilt" => &[
            "sodium",
            "sodium-extra",
            "lithium",
            "ferrite-core",
            "modernfix",
            "krypton",
            "immediatelyfast",
            "entityculling",
            "dynamic-fps",
        ],
        "forge" => &["embeddium", "ferritecore", "modernfix", "entityculling"],
        "neoforge" => &[
            "sodium",
            "sodium-extra",
            "lithium",
            "ferrite-core",
            "modernfix",
            "immediatelyfast",
        ],
        _ => &[],
    }
}

pub fn supports_perf_mods(loader: &str) -> bool {
    !recommended_mods(loader).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_unknown_as_balanced() {
        assert_eq!(Preset::parse(""), Preset::Balanced);
        assert_eq!(Preset::parse("Aikar"), Preset::Aggressive);
        assert_eq!(Preset::parse("off"), Preset::None);
    }

    #[test]
    fn none_has_no_args() {
        assert!(preset_args("none", 4096).is_empty());
    }

    #[test]
    fn args_include_heap_and_encoding() {
        let args = preset_args("balanced", 4096);
        assert!(args.iter().any(|arg| arg == "-Dfile.encoding=UTF-8"));
        assert!(args.iter().any(|arg| arg.starts_with("-XX:G1HeapRegionSize=")));
    }

    #[test]
    fn recommended_mods_include_modernfix_and_sodium_extra() {
        for loader in ["fabric", "quilt"] {
            let mods = recommended_mods(loader);
            assert!(mods.contains(&"modernfix"));
            assert!(mods.contains(&"sodium-extra"));
        }
        assert!(recommended_mods("neoforge").contains(&"sodium-extra"));
        assert!(recommended_mods("neoforge").contains(&"modernfix"));
        assert!(recommended_mods("forge").contains(&"modernfix"));
    }
}

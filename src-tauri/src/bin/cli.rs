use rigtune_lib::{hardware, safety};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(|s| s.as_str()).unwrap_or("summary");

    match mode {
        "scan" | "--json" | "json" => match hardware::run_full_system_scan() {
            Ok(report) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).expect("serialize scan report")
                );
            }
            Err(e) => {
                eprintln!("RigTune scan failed: {e}");
                std::process::exit(1);
            }
        },
        "report" | "markdown" => match hardware::run_full_system_scan() {
            Ok(report) => {
                println!("{}", safety::format_markdown_report(&report));
            }
            Err(e) => {
                eprintln!("RigTune report failed: {e}");
                std::process::exit(1);
            }
        },
        "summary" => match hardware::run_full_system_scan() {
            Ok(report) => {
                println!(
                    "RigTune Score: {}/100 (Freq: {}, Drivers: {}, Debloat: {}, System: {})",
                    report.scores.overall,
                    report.scores.frequencies,
                    report.scores.drivers,
                    report.scores.debloat,
                    report.scores.system
                );
                println!(
                    "CPU: {} | Plan: {} | Live Avg: {} MHz",
                    report.cpu.name, report.cpu.active_power_plan_name, report.cpu.live_average_mhz
                );
                println!(
                    "RAM: {:.0} GB {} @ {} MT/s (Rated: {} MT/s, XMP/EXPO: {:?})",
                    report.memory.total_gb,
                    report.memory.ddr_generation,
                    report.memory.configured_speed_mt,
                    report.memory.estimated_rated_speed_mt,
                    report.memory.xmp_expo_status
                );
                for g in &report.gpus {
                    let pcie_str = match (g.pcie_current_gen, g.pcie_current_width, g.pcie_max_width) {
                        (Some(gen), Some(cw), Some(mw)) => format!("PCIe {gen}.0 x{cw}/x{mw}"),
                        _ => "PCIe N/A".to_string(),
                    };
                    println!(
                        "GPU: {} ({} MB) | Driver: {} | {}",
                        g.name, g.vram_mb, g.driver_version_friendly, pcie_str
                    );
                }
                for d in &report.displays {
                    println!(
                        "Display: {} | {}x{} @ {}Hz (Max {}Hz)",
                        d.friendly_name, d.width, d.height, d.current_hz, d.max_supported_hz
                    );
                }
                println!("Drivers monitored: {} | Errors: {} | Outdated: {}", report.drivers.critical_drivers.len(), report.drivers.problem_count, report.drivers.outdated_count);
                println!("Debloat tweaks applied: {}/{} | Removable Appx: {} | Cache: {:.1} MB", report.debloat.applied_tweak_count, report.debloat.total_tweak_count, report.debloat.removable_bloat_count, report.debloat.cache_summary.total_reclaimable_mb);
                println!("Recommendations ({}):", report.recommendations.len());
                for r in &report.recommendations {
                    println!("  - [{:?}] {} ({})", r.severity, r.title, r.subsystem);
                }
            }
            Err(e) => {
                eprintln!("RigTune summary failed: {e}");
                std::process::exit(1);
            }
        },
        _ => {
            eprintln!("Usage: rigtune-cli [summary|json|markdown]");
            std::process::exit(2);
        }
    }
}

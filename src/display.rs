use crate::checks::Issue;
use crate::metrics::Snapshot;

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";

fn color(p: f32) -> &'static str {
    if p < 70.0 {
        "\x1b[32m"
    } else if p < 90.0 {
        "\x1b[33m"
    } else {
        "\x1b[31m"
    }
}

fn bar(p: f32) -> String {
    let width = 24usize;
    let filled = ((p.clamp(0.0, 100.0) / 100.0) * width as f32).round() as usize;
    format!(
        "{}{}{}{}{}",
        color(p),
        "█".repeat(filled),
        DIM,
        "░".repeat(width - filled),
        RESET
    )
}

pub fn human(b: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    format!("{:.1} {}", v, UNITS[i])
}

fn uptime(secs: u64) -> String {
    format!("{}d {}h {}m", secs / 86400, (secs % 86400) / 3600, (secs % 3600) / 60)
}

pub fn clear_screen() {
    print!("\x1b[2J\x1b[H");
}

pub fn print_snapshot(s: &Snapshot, issues: &[Issue]) {
    println!("{BOLD}{}{RESET}  {DIM}{} · up {}{RESET}", s.hostname, s.os.trim(), uptime(s.uptime_secs));
    println!();
    println!("CPU   {} {:5.1}%   ({} cores)", bar(s.cpu_percent), s.cpu_percent, s.cores);
    println!(
        "RAM   {} {:5.1}%   {} / {}",
        bar(s.mem_percent()),
        s.mem_percent(),
        human(s.mem_used),
        human(s.mem_total)
    );
    if s.swap_total > 0 {
        println!(
            "Swap  {} {:5.1}%   {} / {}",
            bar(s.swap_percent()),
            s.swap_percent(),
            human(s.swap_used),
            human(s.swap_total)
        );
    }
    println!("Load  {:.2} {:.2} {:.2}  (1/5/15 min)", s.load.0, s.load.1, s.load.2);
    println!(
        "Net   ↓ {}/s   ↑ {}/s",
        human(s.net_rx_per_sec as u64),
        human(s.net_tx_per_sec as u64)
    );

    println!("\n{BOLD}Disks{RESET}");
    for d in &s.disks {
        println!(
            "  {:<16} {} {:5.1}%  {} / {}  {DIM}{}{RESET}",
            d.mount,
            bar(d.percent()),
            d.percent(),
            human(d.used),
            human(d.total),
            d.fs
        );
    }

    println!("\n{BOLD}Top processes (CPU){RESET}");
    for p in &s.top_processes {
        println!("  {:>7}  {:<22} {:5.1}%  {}", p.pid, p.name, p.cpu, human(p.mem));
    }

    println!();
    if issues.is_empty() {
        println!("\x1b[32m● All checks passed{RESET}");
    } else {
        for i in issues {
            println!("\x1b[31m● {}{RESET}", i.message);
        }
    }
}

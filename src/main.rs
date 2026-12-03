mod alert;
mod checks;
mod config;
mod display;
mod metrics;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::{path::PathBuf, thread, time::Duration};

#[derive(Parser)]
#[command(name = "sysnary", version, about = "Lightweight VPS monitor")]
struct Cli {
    /// Path to config file (TOML)
    #[arg(short, long, global = true)]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Current System sttatus
    Status {
        #[arg(long)]
        json: bool,
    },
    /// live refresh terminal dashboard
    Watch {
        /// Refresh interval
        #[arg(short, long)]
        interval: Option<u64>,
    },
    /// Run all checks; exit code 2 if any threshold/service fails
    Check {
        #[arg(long)]
        json: bool,
    },
    /// Run continuously and send alerts
    Daemon,
    /// Print an example config to stdout
    Init,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg = config::load(cli.config.as_deref())?;

    match cli.command {
        Cmd::Init => {
            print!("{}", include_str!("../sysnary.example.toml"));
        }
        Cmd::Status { json } => {
            let snap = metrics::Collector::new().sample_once();
            if json {
                println!("{}", serde_json::to_string_pretty(&snap)?);
            } else {
                display::print_snapshot(&snap, &[]);
            }
        }
        Cmd::Check { json } => {
            let snap = metrics::Collector::new().sample_once();
            let issues = checks::evaluate(&snap, &cfg);
            if json {
                let out = serde_json::json!({
                    "ok": issues.is_empty(),
                    "issues": issues.iter().map(|i| &i.message).collect::<Vec<_>>(),
                });
                println!("{out}");
            } else if issues.is_empty() {
                println!("OK - all checks passed");
            } else {
                for i in &issues {
                    println!("CRITICAL - {}", i.message);
                }
            }
            if !issues.is_empty() {
                std::process::exit(2);
            }
        }
        Cmd::Watch { interval } => {
            let secs = interval.unwrap_or(cfg.interval_secs).max(1);
            let mut col = metrics::Collector::new();
            loop {
                let snap = col.sample();
                let issues = checks::evaluate(&snap, &cfg);
                display::clear_screen();
                display::print_snapshot(&snap, &issues);
                println!("\nrefreshing every {secs}s — Ctrl+C to quit");
                thread::sleep(Duration::from_secs(secs));
            }
        }
        Cmd::Daemon => {
            let mut col = metrics::Collector::new();
            let host = sysinfo::System::host_name().unwrap_or_else(|| "vps".into());
            let mut notifier = alert::Notifier::new(cfg.alerts.clone(), host);
            println!("Sysnary daemon started (interval {}s)", cfg.interval_secs);
            loop {
                let snap = col.sample();
                let issues = checks::evaluate(&snap, &cfg);
                println!(
                    "{} cpu={:.1}% mem={:.1}% load={:.2} issues={}",
                    chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                    snap.cpu_percent,
                    snap.mem_percent(),
                    snap.load.0,
                    issues.len()
                );
                notifier.process(&issues);
                thread::sleep(Duration::from_secs(cfg.interval_secs.max(1)));
            }
        }
    }
    Ok(())
}

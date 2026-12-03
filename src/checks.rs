use crate::config::{Config, Service};
use crate::metrics::Snapshot;
use anyhow::{anyhow, Result};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub struct Issue {
    pub key: String,
    pub message: String,
}

pub fn evaluate(snap: &Snapshot, cfg: &Config) -> Vec<Issue> {
    let t = &cfg.thresholds;
    let mut issues = Vec::new();
    let mut add = |key: &str, message: String| {
        issues.push(Issue {
            key: key.to_string(),
            message,
        })
    };

    if snap.cpu_percent > t.cpu_percent {
        add(
            "cpu",
            format!("CPU at {:.1}% (limit {:.0}%)", snap.cpu_percent, t.cpu_percent),
        );
    }
    if snap.mem_percent() > t.mem_percent {
        add(
            "mem",
            format!("Memory at {:.1}% (limit {:.0}%)", snap.mem_percent(), t.mem_percent),
        );
    }
    if snap.swap_total > 0 && snap.swap_percent() > t.swap_percent {
        add(
            "swap",
            format!("Swap at {:.1}% (limit {:.0}%)", snap.swap_percent(), t.swap_percent),
        );
    }
    let per_core = snap.load.0 / snap.cores as f64;
    if per_core > t.load_per_core {
        add(
            "load",
            format!(
                "Load {:.2} on {} cores ({:.2}/core, limit {:.2})",
                snap.load.0, snap.cores, per_core, t.load_per_core
            ),
        );
    }
    for d in &snap.disks {
        if d.percent() > t.disk_percent {
            add(
                &format!("disk:{}", d.mount),
                format!("Disk {} at {:.1}% (limit {:.0}%)", d.mount, d.percent(), t.disk_percent),
            );
        }
    }
    for s in &cfg.services {
        let (name, result) = match s {
            Service::Tcp { name, host, port } => (name, check_tcp(host, *port)),
            Service::Http {
                name,
                url,
                expect_status,
            } => (name, check_http(url, *expect_status)),
        };
        if let Err(e) = result {
            add(&format!("service:{name}"), format!("Service '{name}' is DOWN: {e}"));
        }
    }
    issues
}

fn check_tcp(host: &str, port: u16) -> Result<()> {
    let addr = (host, port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| anyhow!("cannot resolve {host}"))?;
    TcpStream::connect_timeout(&addr, Duration::from_secs(5))?;
    Ok(())
}

fn check_http(url: &str, expect: Option<u16>) -> Result<()> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .build();
    let status = match agent.get(url).call() {
        Ok(r) => r.status(),
        Err(ureq::Error::Status(code, _)) => code,
        Err(e) => return Err(anyhow!("{e}")),
    };
    let ok = match expect {
        Some(want) => status == want,
        None => (200..400).contains(&status),
    };
    if ok {
        Ok(())
    } else {
        Err(anyhow!("unexpected HTTP status {status}"))
    }
}

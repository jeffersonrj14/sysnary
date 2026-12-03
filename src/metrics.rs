use serde::Serialize;
use std::time::Instant;
use sysinfo::{Disks, Networks, System, MINIMUM_CPU_UPDATE_INTERVAL};

#[derive(Serialize, Clone)]
pub struct DiskInfo {
    pub mount: String,
    pub fs: String,
    pub total: u64,
    pub used: u64,
}

impl DiskInfo {
    pub fn percent(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            self.used as f32 / self.total as f32 * 100.0
        }
    }
}

#[derive(Serialize, Clone)]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub mem: u64,
}

#[derive(Serialize)]
pub struct Snapshot {
    pub hostname: String,
    pub os: String,
    pub uptime_secs: u64,
    pub cpu_percent: f32,
    pub cores: usize,
    pub load: (f64, f64, f64),
    pub mem_total: u64,
    pub mem_used: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub disks: Vec<DiskInfo>,
    pub net_rx_per_sec: f64,
    pub net_tx_per_sec: f64,
    pub top_processes: Vec<ProcInfo>,
}

impl Snapshot {
    pub fn mem_percent(&self) -> f32 {
        pct(self.mem_used, self.mem_total)
    }
    pub fn swap_percent(&self) -> f32 {
        pct(self.swap_used, self.swap_total)
    }
}

fn pct(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        used as f32 / total as f32 * 100.0
    }
}

pub struct Collector {
    sys: System,
    disks: Disks,
    networks: Networks,
    last: Instant,
}

impl Collector {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        // CPU usage is a delta
        sys.refresh_cpu();
        std::thread::sleep(MINIMUM_CPU_UPDATE_INTERVAL);
        Self {
            sys,
            disks: Disks::new_with_refreshed_list(),
            networks: Networks::new_with_refreshed_list(),
            last: Instant::now(),
        }
    }

    pub fn sample(&mut self) -> Snapshot {
        self.sys.refresh_cpu();
        self.sys.refresh_memory();
        self.sys.refresh_processes();
        self.disks.refresh();
        self.networks.refresh();

        let elapsed = self.last.elapsed().as_secs_f64().max(0.001);
        self.last = Instant::now();

        let (mut rx, mut tx) = (0u64, 0u64);
        for (name, data) in self.networks.iter() {
            if name == "lo" {
                continue;
            }
            rx += data.received();
            tx += data.transmitted();
        }

        let mut disks: Vec<DiskInfo> = Vec::new();
        for d in self.disks.list() {
            let fs = d.file_system().to_string_lossy().to_string();
            let skip = ["tmpfs", "devtmpfs", "squashfs", "overlay", "proc", "sysfs"];
            if d.total_space() == 0 || skip.contains(&fs.as_str()) {
                continue;
            }
            let mount = d.mount_point().to_string_lossy().to_string();
            if disks.iter().any(|x| x.mount == mount) {
                continue;
            }
            disks.push(DiskInfo {
                mount,
                fs,
                total: d.total_space(),
                used: d.total_space().saturating_sub(d.available_space()),
            });
        }

        let mut procs: Vec<ProcInfo> = self
            .sys
            .processes()
            .values()
            .map(|p| ProcInfo {
                pid: p.pid().as_u32(),
                name: p.name().to_string(),
                cpu: p.cpu_usage(),
                mem: p.memory(),
            })
            .collect();
        procs.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal));
        procs.truncate(5);

        let l = System::load_average();
        Snapshot {
            hostname: System::host_name().unwrap_or_else(|| "unknown".into()),
            os: format!(
                "{} {}",
                System::name().unwrap_or_default(),
                System::os_version().unwrap_or_default()
            ),
            uptime_secs: System::uptime(),
            cpu_percent: self.sys.global_cpu_info().cpu_usage(),
            cores: self.sys.cpus().len().max(1),
            load: (l.one, l.five, l.fifteen),
            mem_total: self.sys.total_memory(),
            mem_used: self.sys.used_memory(),
            swap_total: self.sys.total_swap(),
            swap_used: self.sys.used_swap(),
            disks,
            net_rx_per_sec: rx as f64 / elapsed,
            net_tx_per_sec: tx as f64 / elapsed,
            top_processes: procs,
        }
    }
}

impl Collector {
    /// Sample after a short warm-up 
    pub fn sample_once(mut self) -> Snapshot {
        std::thread::sleep(std::time::Duration::from_millis(500));
        self.sample()
    }
}

use anyhow::Result;
use std::{io::Write, time::Instant};
use sysinfo::{Disks, Networks, System};

pub struct Monitor {
    system: System,
    disks: Disks,
    networks: Networks,
    last: Instant,
}

pub struct ProcessRow {
    pub name: String,
    pub memory: u64,
    pub cpu: f32,
}
impl Monitor {
    pub fn cores(&self) -> Vec<f32> {
        self.system.cpus().iter().map(|c| c.cpu_usage()).collect()
    }
    pub fn top(&mut self, memory: bool) -> Vec<ProcessRow> {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate};
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        let mut rows: Vec<_> = self.system.processes().values().collect();
        rows.sort_by(|a, b| {
            if memory {
                b.memory().cmp(&a.memory())
            } else {
                b.cpu_usage().total_cmp(&a.cpu_usage())
            }
        });
        rows.into_iter()
            .take(5)
            .map(|p| ProcessRow {
                name: p.name().to_string_lossy().into_owned(),
                memory: p.memory(),
                cpu: p.cpu_usage(),
            })
            .collect()
    }
}
pub struct Snapshot {
    pub cpu: f32,
    pub cores: usize,
    pub memory_used: u64,
    pub memory_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub uptime: u64,
    pub disks: Vec<Disk>,
    pub networks: Vec<Network>,
}

pub struct Disk {
    pub mount: String,
    pub used: u64,
    pub total: u64,
}

pub struct Network {
    pub name: String,
    pub received: u64,
    pub transmitted: u64,
}

impl Monitor {
    pub fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_all();
        system.refresh_memory();
        Self {
            system,
            disks: Disks::new_with_refreshed_list(),
            networks: Networks::new_with_refreshed_list(),
            last: Instant::now(),
        }
    }

    pub fn sample(&mut self) -> Snapshot {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.disks.refresh(true);
        self.networks.refresh(true);
        let elapsed = self.last.elapsed().as_secs_f64().max(0.001);
        self.last = Instant::now();
        let mut disks: Vec<_> = self
            .disks
            .iter()
            .map(|disk| Disk {
                mount: disk.mount_point().display().to_string(),
                used: disk.total_space().saturating_sub(disk.available_space()),
                total: disk.total_space(),
            })
            .collect();
        disks.sort_by(|a, b| a.mount.cmp(&b.mount));
        let mut networks: Vec<_> = self
            .networks
            .iter()
            .map(|(name, data)| Network {
                name: name.clone(),
                received: (data.received() as f64 / elapsed) as u64,
                transmitted: (data.transmitted() as f64 / elapsed) as u64,
            })
            .collect();
        networks.sort_by(|a, b| a.name.cmp(&b.name));
        Snapshot {
            cpu: self.system.global_cpu_usage(),
            cores: self.system.cpus().len(),
            memory_used: self.system.used_memory(),
            memory_total: self.system.total_memory(),
            swap_used: self.system.used_swap(),
            swap_total: self.system.total_swap(),
            uptime: System::uptime(),
            disks,
            networks,
        }
    }
}

pub fn size(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["o", "Kio", "Mio", "Gio", "Tio", "Pio", "Eio"] {
        if value < 1024.0 || unit == "Eio" {
            return format!("{value:.1} {unit}");
        }
        value /= 1024.0;
    }
    format!("{bytes} o")
}

pub fn percent(used: u64, total: u64) -> u64 {
    (u128::from(used.min(total)) * 100)
        .checked_div(u128::from(total))
        .unwrap_or(0) as u64
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section {
    All,
    Core,
    Disks,
    Network,
}

impl Section {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Core,
            Self::Core => Self::Disks,
            Self::Disks => Self::Network,
            Self::Network => Self::All,
        }
    }

    pub fn label(self, lang: crate::config::Lang) -> &'static str {
        match self {
            Self::All => lang.text("Tout", "All"),
            Self::Core => "CPU/RAM",
            Self::Disks => lang.text("Disques", "Disks"),
            Self::Network => lang.text("Réseau", "Network"),
        }
    }
}

impl Snapshot {
    pub fn lines(&self, section: Section, lang: crate::config::Lang) -> Vec<String> {
        let mut lines = Vec::new();
        if matches!(section, Section::All | Section::Core) {
            lines.extend([
                format!(
                    "CPU       {:5.1} % · {} {}",
                    self.cpu,
                    self.cores,
                    lang.text("cœurs", "cores")
                ),
                format!(
                    "{}   {} / {}",
                    lang.text("Mémoire", "Memory"),
                    size(self.memory_used),
                    size(self.memory_total)
                ),
                format!(
                    "Swap      {} / {}",
                    size(self.swap_used),
                    size(self.swap_total)
                ),
                format!(
                    "{}  {} {} {:02} h {:02} min",
                    lang.text("Activité", "Uptime"),
                    self.uptime / 86400,
                    lang.text("j", "d"),
                    self.uptime / 3600 % 24,
                    self.uptime / 60 % 60
                ),
            ]);
        }
        if matches!(section, Section::All | Section::Disks) {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(
                lang.text("DISQUES · utilisé / capacité", "DISKS · used / capacity")
                    .into(),
            );
            for disk in &self.disks {
                lines.push(format!(
                    "{}  {} / {}",
                    disk.mount.escape_debug(),
                    size(disk.used),
                    size(disk.total)
                ));
            }
            if self.disks.is_empty() {
                lines.push(
                    lang.text("Aucun volume accessible", "No volumes available")
                        .into(),
                );
            }
        }
        if matches!(section, Section::All | Section::Network) {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(
                lang.text(
                    "RÉSEAU · réception / envoi par seconde",
                    "NETWORK · received / sent per second",
                )
                .into(),
            );
            for network in &self.networks {
                lines.push(format!(
                    "{}  ↓ {}/s  ↑ {}/s",
                    network.name.escape_debug(),
                    size(network.received),
                    size(network.transmitted)
                ));
            }
            if self.networks.is_empty() {
                lines.push(
                    lang.text("Aucune interface accessible", "No interfaces available")
                        .into(),
                );
            }
        }
        lines
    }

    pub fn write(&self, lang: crate::config::Lang, mut out: impl Write) -> Result<()> {
        for line in self.lines(Section::All, lang) {
            writeln!(out, "{line}")?;
        }
        Ok(())
    }
}

/// Compact, scriptable views. Never include full command lines or arguments.
pub fn summary(
    top: bool,
    memory: bool,
    lang: crate::config::Lang,
    out: &mut impl Write,
) -> Result<()> {
    if top {
        let mut monitor = Monitor::new();
        monitor.top(memory);
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        writeln!(
            out,
            "     CPU          RAM    {}",
            lang.text("Processus", "Process")
        )?;
        for p in monitor.top(memory) {
            writeln!(
                out,
                "{:>7.1}%   {:>10}    {}",
                p.cpu,
                size(p.memory),
                p.name.escape_debug()
            )?;
        }
    } else {
        let mut volumes = Monitor::new().sample().disks;
        volumes.sort_by_key(|d| d.total.saturating_sub(d.used));
        writeln!(
            out,
            "{:>10}   {:>10}   {:>7}   {}",
            lang.text("Libre", "Free"),
            lang.text("Capacité", "Capacity"),
            lang.text("Utilisé", "Used"),
            lang.text("Volume", "Volume")
        )?;
        for d in volumes {
            let n = percent(d.used, d.total);
            writeln!(
                out,
                "{:>10}   {:>10}   {:>3} % {:>2}   {}",
                size(d.total.saturating_sub(d.used)),
                size(d.total),
                n,
                if n >= 90 { "!" } else { "" },
                d.mount.escape_debug()
            )?;
        }
    }
    Ok(())
}

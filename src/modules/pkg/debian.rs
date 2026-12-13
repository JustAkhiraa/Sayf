//! Read APT's solver output without privilege. Keep actual execution with APT
//! and dpkg. The preview is advisory and never suppresses a native prompt.
use super::{Step, UpdatePlan, report};
use crate::{config::Theme, os::Host};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
};

pub(super) fn backend(host: &Host) -> Result<&'static str> {
    if std::env::var("SAYF_DEBIAN_BACKEND").as_deref() == Ok("nala") {
        ensure!(
            host.tool("nala").is_some(),
            "Nala demandé mais introuvable. Retirez SAYF_DEBIAN_BACKEND pour utiliser APT."
        );
        return Ok("nala");
    }
    if host.tool("apt-get").is_some() {
        return Ok("apt-get");
    }
    ensure!(
        host.tool("nala").is_some(),
        "APT introuvable. Vérifiez le PATH et l’installation de votre distribution."
    );
    Ok("nala")
}
impl Step {
    pub(super) fn action(&self) -> Option<&str> {
        self.args
            .get(if self.program.file_name()? == "sudo" {
                2
            } else {
                0
            })?
            .to_str()
    }
    pub(super) fn apt(&self) -> Option<&Path> {
        let path = if self.program.file_name()? == "sudo" {
            Path::new(self.args.get(1)?)
        } else {
            self.program.as_path()
        };
        (path.file_name()? == "apt-get").then_some(path)
    }
}
#[derive(Default, Debug)]
pub(super) struct Forecast {
    pub upgrades: BTreeMap<String, (String, String)>,
    pub installs: BTreeSet<String>,
    pub removals: BTreeSet<String>,
    pub held: BTreeMap<String, String>,
    pub notes: Vec<String>,
}
impl Forecast {
    fn parse(text: &str) -> Self {
        let mut f = Self::default();
        let mut reason = None;
        for line in text.lines() {
            let lower = line.to_lowercase();
            if lower.contains("have been kept back:") || lower.contains("deferred due to phasing:")
            {
                reason = Some(if lower.contains("phasing") {
                    "déploiement progressif"
                } else {
                    "motif inconnu"
                });
                continue;
            }
            if let Some(why) = reason
                && line.starts_with("  ")
            {
                // With -V, APT appends a parenthesized version change to each name.
                for name in line.split_whitespace().take_while(|s| !s.starts_with('(')) {
                    f.held.insert(name.to_string(), why.into());
                }
                continue;
            }
            reason = None;
            let fields = line.split_whitespace().collect::<Vec<_>>();
            match fields.as_slice() {
                ["Inst", name, old, new, ..] if old.starts_with('[') && new.starts_with('(') => {
                    f.upgrades.insert(
                        name.to_string(),
                        (
                            old.trim_matches(['[', ']']).into(),
                            new.trim_matches(['(', ')']).into(),
                        ),
                    );
                }
                ["Inst", name, ..] => {
                    f.installs.insert(name.to_string());
                }
                ["Remv" | "Purg", name, ..] => {
                    f.removals.insert(name.to_string());
                }
                _ if line.starts_with("W:")
                    || line.starts_with("E:")
                    || line.starts_with("N:")
                    || line.starts_with("Need to get ")
                    || line.starts_with("After this operation") =>
                {
                    f.notes.push(line.to_string())
                }
                _ => {}
            }
        }
        f
    }
    pub(super) fn print(
        &self,
        out: &mut impl Write,
        full: bool,
        theme: Option<Theme>,
    ) -> io::Result<()> {
        writeln!(out, "\n  ╱ SAYF   ·   Plan APT   ·   estimation")?;
        let sep = if crossterm::terminal::size().is_ok_and(|(w, _)| w < 65) {
            "\n     "
        } else {
            "  ·  "
        };
        writeln!(
            out,
            "     {} mises à jour{sep}{} retenus{sep}{} retraits{sep}{} nouveaux",
            self.upgrades.len(),
            self.held.len(),
            self.removals.len(),
            self.installs.len()
        )?;
        let limit = if full { usize::MAX } else { 3 };
        for (pkg, (old, new)) in self.upgrades.iter().take(limit) {
            writeln!(
                out,
                "     {pkg}  {old} → {}",
                report::change(old, new, theme.is_some_and(Theme::allows_color))
            )?;
        }
        if self.upgrades.len() > limit {
            writeln!(out, "     + {} autres", self.upgrades.len() - limit)?;
        }
        for pkg in &self.installs {
            writeln!(out, "   + {pkg}")?;
        }
        for (pkg, reason) in self.held.iter().take(limit) {
            writeln!(out, "   · {pkg}  ·  {reason}")?;
        }
        if self.held.len() > limit {
            writeln!(
                out,
                "     + {} retenus · sf plan pour les détails",
                self.held.len() - limit
            )?;
        }
        if !self.removals.is_empty() {
            writeln!(out, "   ! Suppressions prévues")?;
            let db = Installed::read();
            for pkg in &self.removals {
                let size = db
                    .as_ref()
                    .and_then(|d| d.key(pkg).and_then(|k| d.kib.get(k)))
                    .map_or_else(
                        || "taille inconnue".into(),
                        |n| crate::modules::sys::size(n.saturating_mul(1024)),
                    );
                writeln!(out, "   − {pkg} · {size}")?;
            }
        }
        for note in &self.notes {
            writeln!(out, "     {note}")?;
        }
        Ok(())
    }
}
impl UpdatePlan {
    pub(super) fn forecast(&self, step: &Step) -> Result<Forecast> {
        let apt = step.apt().context("APT indisponible")?;
        let skip = if step.program == apt { 0 } else { 2 };
        let result = Command::new(apt)
            .arg("--simulate")
            .args(self.args(step).skip(skip))
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .output()
            .context("Simulation APT")?;
        let stdout = String::from_utf8_lossy(&result.stdout);
        let stderr = String::from_utf8_lossy(&result.stderr);
        ensure!(
            result.status.success(),
            "Simulation APT interrompue. Aucun changement appliqué par cette étape.\n{stderr}\n{stdout}"
        );
        let forecast = Forecast::parse(&format!("{stdout}\n{stderr}"));
        ensure!(
            forecast.removals.is_empty() || step.action() == Some("remove"),
            "Retrait imprévu. Installez séparément après vérification des conflits."
        );
        Ok(forecast)
    }
    pub fn inspect(&self, out: &mut impl Write) -> Result<()> {
        writeln!(out, "{}", self.preview())?;
        for step in self
            .planned()
            .filter(|s| s.apt().is_some() && s.action() != Some("update"))
        {
            self.forecast(step)?.print(out, true, None)?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn held_versions_are_not_packages() {
        let f = Forecast::parse(
            "The following packages have been kept back:\n   linux-base (4.10 => 4.12)\n   libfoo:amd64 (1:2.1 => 1:2.2)\n0 upgraded, 0 newly installed, 0 to remove and 2 not upgraded.",
        );
        assert_eq!(f.held.len(), 2);
        assert!(f.held.contains_key("linux-base"));
        assert!(f.held.contains_key("libfoo:amd64"));
    }

    #[test]
    fn distinguishes_installs_and_records_holds() {
        let src = "The following packages have been kept back:\n  held-1 held-2\nThe following upgrades have been deferred due to phasing:\n  staged\nInst foo [1.2] (1.3 Debian:stable [amd64])\nInst extra (1.0 Debian:stable [amd64])\nRemv legacy [1]\nConf foo (1.3 Debian:stable [amd64])";
        let f = Forecast::parse(src);
        assert_eq!(f.upgrades["foo"].1, "1.3");
        assert!(f.installs.contains("extra"));
        assert_eq!(f.held.len(), 3);
        assert_eq!(f.held["staged"], "déploiement progressif");
        assert!(f.removals.contains("legacy"));
    }
}

#[derive(Default)]
pub(super) struct Installed {
    versions: BTreeMap<String, String>,
    kib: BTreeMap<String, u64>,
}
impl Installed {
    pub fn read() -> Option<Self> {
        let fields = r"-f=${binary:Package}\t${Version}\t${Installed-Size}\t${db:Status-Status}\n";
        let result = Command::new("dpkg-query")
            .args(["-W", fields])
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .output()
            .ok()?;
        if !result.status.success() {
            return None;
        }
        Some(Self::parse(&String::from_utf8_lossy(&result.stdout)))
    }
    fn parse(lines: &str) -> Self {
        let mut inventory = Self::default();
        for line in lines.lines() {
            let mut columns = line.split('\t');
            let (Some(pkg), Some(version), Some(size), Some("installed")) = (
                columns.next(),
                columns.next(),
                columns.next(),
                columns.next(),
            ) else {
                continue;
            };
            inventory.versions.insert(pkg.into(), version.into());
            if let Ok(kib) = size.parse() {
                inventory.kib.insert(pkg.into(), kib);
            }
        }
        inventory
    }
    fn key<'a>(&'a self, name: &'a str) -> Option<&'a str> {
        if self.versions.contains_key(name) {
            return Some(name);
        }
        let prefix = format!("{name}:");
        let mut candidates = self
            .versions
            .range(prefix.clone()..)
            .take_while(|(n, _)| n.starts_with(&prefix));
        let (key, _) = candidates.next()?;
        candidates.next().is_none().then_some(key)
    }
    pub fn count(&self, expected: &BTreeMap<String, String>, report: &mut report::Report) -> usize {
        let mut count = 0;
        for (name, target) in expected {
            let version = self.key(name).and_then(|k| self.versions.get(k));
            if version == Some(target) {
                count += 1;
            } else {
                report.record(&format!(
                    "{name} · attendu {target} · observé {}",
                    version.map_or("non confirmé", String::as_str)
                ));
            }
        }
        count
    }
}
#[cfg(test)]
mod installed_tests {
    use super::*;
    #[test]
    fn verify_versions_and_architecture() {
        let db = Installed::parse(
            "foo:amd64\t1.1\t20\tinstalled\nbar:amd64\t1.1\t10\tinstalled\nbar:i386\t1.2\t10\tinstalled\nold\t3\t0\tconfig-files",
        );
        let mut report = report::Report::default();
        let wanted = [
            ("foo".into(), "1.1".into()),
            ("bar".into(), "1.2".into()),
            ("old".into(), "3".into()),
        ]
        .into_iter()
        .collect();
        assert_eq!(db.count(&wanted, &mut report), 1);
        assert_eq!(report.lines.len(), 2);
    }
}

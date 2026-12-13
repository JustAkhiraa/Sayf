//! Compact the WinGet transcript without changing the packages it upgrades.
use super::pkg::report;
use crate::{
    config::Theme,
    terminal::{Ink, paint},
};
use anyhow::{Context, Result, bail};
use std::{
    collections::{BTreeMap, VecDeque},
    io::{self, BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
};

#[derive(Default)]
struct Progress {
    versions: BTreeMap<String, String>,
    planned: Option<usize>,
    explicit: Vec<String>,
    table: usize,
    current: Option<String>,
    success: usize,
    failed: Vec<String>,
    pending: Vec<String>,
    live: bool,
    color: Option<Theme>,
}

impl Progress {
    fn status(&self, out: &mut impl Write, text: &str) -> io::Result<()> {
        if self.live {
            let width = crossterm::terminal::size().map_or(72, |s| s.0.saturating_sub(2) as usize);
            write!(
                out,
                "\r\x1b[2K  {}",
                paint(
                    text.chars().take(width).collect::<String>(),
                    Ink::Accent,
                    self.color
                )
            )?;
            out.flush()?;
        }
        Ok(())
    }

    fn finish(&mut self, out: &mut impl Write, ok: Option<bool>) -> io::Result<()> {
        let Some(label) = self.current.take() else {
            return Ok(());
        };
        if self.live {
            write!(out, "\r\x1b[2K")?;
        }
        match ok {
            Some(true) => {
                self.success += 1;
                let display = if let Some((before, new)) = label.rsplit_once(" → ")
                    && let Some(old) = before.split_whitespace().last()
                {
                    format!(
                        "{before} → {}",
                        report::change(old, new, self.color.is_some_and(Theme::allows_color))
                    )
                } else {
                    label
                };
                writeln!(out, "  {} {display}", paint("✓", Ink::Success, self.color))
            }
            Some(false) => {
                self.failed.push(label.clone());
                writeln!(out, "  ✗ {label}")
            }
            None => {
                self.pending.push(label.clone());
                writeln!(out, "  · {label}")
            }
        }
    }

    fn line(&mut self, line: &str, out: &mut impl Write) -> io::Result<()> {
        let lower = line.to_lowercase();
        if line.starts_with("-----") {
            self.table += 1;
            return Ok(());
        }
        if self.table > 0 && self.current.is_none() && !line.starts_with('(') {
            let parts: Vec<_> = line.split_whitespace().collect();
            if let Some(i) = parts.iter().rposition(|v| {
                v.contains('.')
                    && v.chars().any(|c| c.is_ascii_alphabetic())
                    && v.chars()
                        .all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c))
            }) && i > 0
                && i + 2 < parts.len()
                && parts[i + 1].starts_with(|c: char| c.is_ascii_digit())
            {
                self.versions.insert(parts[i].into(), parts[i + 1].into());
                if self.table == 2 {
                    self.explicit.push(parts[i].to_owned())
                }
                return Ok(());
            }
        }
        if let Some((step, description)) = line.strip_prefix('(').and_then(|l| l.split_once(')'))
            && let Some((index, total)) = step.split_once('/')
            && let (Ok(index), Ok(total)) = (index.parse::<usize>(), total.parse::<usize>())
            && index > 0
            && index <= total
            && let Some((name, rest)) = description.trim().split_once('[')
            && let Some((id, version)) = rest.split_once(']')
        {
            self.finish(out, None)?;
            let name = name
                .trim()
                .split_once(' ')
                .map_or(id, |(_, name)| name.trim());
            let old = self
                .versions
                .get(id)
                .map(|s| format!("{s} → "))
                .unwrap_or_default();
            let version = version.split_whitespace().last().unwrap_or("");
            self.planned = Some(total);
            let label = format!("{index:>2}/{total}  {name}  ·  {old}{version}");
            self.status(
                out,
                &format!(
                    "➜ {}  {label}",
                    report::bar(self.success + self.failed.len(), total)
                ),
            )?;
            self.current = Some(label);
        } else if lower.contains("installé correctement")
            || lower.contains("successfully installed")
            || lower.contains("successfully upgraded")
            || lower.contains("mise à niveau réussie")
        {
            self.finish(out, Some(true))?;
        } else if lower.contains("failed") || lower.contains("échec") || lower.contains("a échoué")
        {
            self.finish(out, Some(false))?;
        } else if let Some(label) = &self.current {
            if let Some(data) = report::transfer(line) {
                self.status(out, &format!("↓ {data}  ·  {label}"))?;
            } else if lower.contains("administrat") {
                self.status(out, &format!("⚠ Autorisation administrateur · {label}"))?;
            } else if lower.starts_with("téléchargement") || lower.starts_with("downloading") {
                self.status(out, &format!("↓ Téléchargement · {label}"))?;
            } else if lower.starts_with("démarrage") || lower.starts_with("starting package") {
                self.status(out, &format!("➜ Installation · {label}"))?;
            }
        }
        Ok(())
    }
}

pub(super) fn run(
    command: &mut Command,
    color: Option<Theme>,
    live: bool,
    diagnostics: &mut VecDeque<String>,
    session: &mut report::Report,
) -> Result<()> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Démarrage de WinGet")?;
    let stdout = child.stdout.take().context("Sortie WinGet")?;
    let stderr = child.stderr.take().context("Diagnostics WinGet")?;
    let errors = std::thread::spawn(move || {
        BufReader::new(stderr).lines().map_while(Result::ok).fold(
            VecDeque::new(),
            |mut tail, line| {
                if tail.len() == 10 {
                    tail.pop_front();
                }
                tail.push_back(line);
                tail
            },
        )
    });
    let mut progress = Progress {
        live: live && !session.calm,
        color,
        ..Default::default()
    };
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "\n  {}  ·  Windows\n  Recherche des mises à jour…",
        paint("SAYF  /  Applications", Ink::Accent, color)
    )?;
    let mut buffer = Vec::new();
    let result = (|| -> Result<()> {
        for byte in BufReader::new(stdout)
            .bytes()
            .chain(std::iter::once(Ok(b'\n')))
        {
            match byte? {
                b'\n' | b'\r' => {
                    let line: String = String::from_utf8_lossy(&buffer)
                        .trim()
                        .chars()
                        .filter(|c| !c.is_control())
                        .collect();
                    buffer.clear();
                    if line.len() < 3 {
                        continue;
                    }
                    if diagnostics.len() == 10 {
                        diagnostics.pop_front();
                    }
                    diagnostics.push_back(line.clone());
                    session.manager = "WinGet".into();
                    session.record(&line);
                    session.reboot |= report::reboot_signal(&line);
                    progress.line(&line, &mut out)?;
                }
                b if buffer.len() < 16384 => buffer.push(b),
                _ => {}
            }
        }
        Ok(())
    })();
    let status = child.wait()?;
    diagnostics.extend(errors.join().unwrap_or_default());
    result?;
    progress.finish(&mut out, None)?;
    let nothing = status.code() == Some(0x8a15002bu32 as i32);
    let ok = status.success() || nothing;
    if ok && progress.success == 0 && progress.pending.is_empty() && progress.failed.is_empty() {
        writeln!(out, "  ✓ WinGet terminé · aucune installation signalée")?;
    } else {
        writeln!(
            out,
            "\n  {}  ·  {} réussies  ·  {} échecs  ·  {} à vérifier",
            paint("Bilan", Ink::Accent, color),
            progress.success,
            progress.failed.len(),
            progress.pending.len()
        )?;
    }
    session.planned = progress.planned;
    session.confirmed = if progress.success > 0 {
        Some(progress.success)
    } else {
        None
    };
    session.warning |= !progress.failed.is_empty() || !progress.pending.is_empty();
    if session.planned.is_some() {
        writeln!(out, "  ╱ {}", session.balance())?;
    }
    session.withheld = progress.explicit.len();
    for id in progress.explicit {
        session.hold(&id, "ciblage explicite requis");
        writeln!(out, "  ↳ À cibler séparément · {id}")?;
    }
    if !ok || !progress.failed.is_empty() {
        let detail = diagnostics
            .iter()
            .rev()
            .find(|line| {
                let lower = line.to_lowercase();
                lower.contains("error")
                    || lower.contains("failed")
                    || lower.contains("erreur")
                    || lower.contains("échoué")
                    || lower.contains("échec")
            })
            .or_else(|| diagnostics.back())
            .cloned()
            .unwrap_or_default();
        bail!("WinGet ({status}) · {detail}\nRelancez avec --verbose pour le journal complet.")
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn french_transcript() -> Result<()> {
        let mut p = Progress::default();
        let mut output = Vec::new();
        for line in [
            "-------",
            "7-Zip 26.04 (x64)  7zip.7zip 26.04 26.06",
            "-------",
            "Discord Discord.Discord 1.0.9268 1.0.9273",
            "(1/26) Trouvé 7-Zip [7zip.7zip] Version 26.06",
            "Téléchargement en cours https://example.org",
            "Installé correctement",
            "(2/26) Found Git [Git.Git] Version 2.56",
            "Installer failed",
        ] {
            p.line(line, &mut output)?;
        }
        assert_eq!(p.explicit, ["Discord.Discord"]);
        assert_eq!(p.success, 1);
        assert_eq!(p.failed.len(), 1);
        let text = String::from_utf8(output)?;
        assert!(text.contains("1/26  7-Zip  ·  26.04 → 26.06"));
        assert!(!text.contains("https"));
        Ok(())
    }
}

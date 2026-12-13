//! Compact only recognised Nala/Flatpak output. The manager keeps the terminal
//! for stdin and stderr, including sudo, debconf and permission questions.
use super::{
    PlanOption, Step, UpdatePlan,
    report::{self, Report},
};
use crate::{
    config::Theme,
    terminal::{Ink, paint},
};
use anyhow::{Context, Result, ensure};
use std::{
    io::{self, IsTerminal, Read, Write},
    path::Path,
    process::Stdio,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    Index,
    Upgrade,
    Flatpak,
    Nala,
}

impl Step {
    pub(super) fn linux_tool(&self) -> Option<Tool> {
        let mut program = self.program.as_path();
        let mut args = self.args.as_slice();
        if program.file_name()? == "sudo" {
            let [separator, binary, tail @ ..] = args else {
                return None;
            };
            if separator != "--" {
                return None;
            }
            program = Path::new(binary);
            args = tail;
        }
        match program.file_name()?.to_str()? {
            "apt-get" | "nala" => Some(match args.first()?.to_str()? {
                "update" => Tool::Index,
                "upgrade" => Tool::Upgrade,
                _ => Tool::Nala,
            }),
            "flatpak" => Some(Tool::Flatpak),
            _ => None,
        }
    }
}

impl UpdatePlan {
    pub fn compact_linux(&self) -> bool {
        !self.enabled(PlanOption::Verbose) && self.planned().all(|s| s.linux_tool().is_some())
    }

    pub fn run_linux(&self, theme: Theme, completed: &mut usize) -> Result<()> {
        self.linux_report(theme, completed, &mut Report::default())
    }
    pub fn linux_report(
        &self,
        theme: Theme,
        completed: &mut usize,
        session: &mut Report,
    ) -> Result<()> {
        session.manager = if self.planned().any(|s| s.apt().is_some()) {
            "APT"
        } else if self
            .planned()
            .any(|s| s.linux_tool() != Some(Tool::Flatpak))
        {
            "Nala"
        } else {
            "Flatpak"
        }
        .into();
        ensure!(
            self.compact_linux() && !self.enabled(PlanOption::Simulation),
            "Plan Linux invalide"
        );
        let total = self.step_count();
        let start = Instant::now();
        let color = crate::terminal::color_enabled(io::stdout().is_terminal()).then_some(theme);
        let mut out = io::stdout().lock();
        let mut reboot = false;
        for (index, step) in self.planned().enumerate() {
            let tool = step.linux_tool().context("Gestionnaire inconnu")?;
            let apt = step.apt().is_some();
            let label = match tool {
                Tool::Index if apt => "Sources  ·  APT",
                Tool::Upgrade if apt => "Paquets système  ·  APT",
                Tool::Index => "Sources  ·  Nala",
                Tool::Upgrade => "Paquets système  ·  Nala",
                Tool::Flatpak if step.args.first().is_some_and(|a| a == "update") => {
                    "Applications  ·  Flatpak"
                }
                _ => step.label,
            };
            let badge = paint(format!(" {}/{} ", index + 1, total), Ink::Badge, color);
            writeln!(
                out,
                "\n  {badge}  {}  {}",
                paint(label, Ink::Accent, color),
                report::bar(index, total)
            )?;
            out.flush()?;
            let mut view = View::new(color);
            view.apt = apt;
            if apt && tool != Tool::Index {
                let forecast = self.forecast(step)?;
                forecast.print(&mut out, false, color)?;
                for (name, reason) in &forecast.held {
                    session.hold(name, reason);
                }
                for (name, (old, new)) in &forecast.upgrades {
                    session.record(&format!("{name}  {old} → {new}"));
                }
                session.planned = Some(session.planned.unwrap_or(0) + forecast.upgrades.len());
                session.withheld += forecast.held.len();
                session.removed += forecast.removals.len();
                session.warning |= !forecast.notes.is_empty();
                view.upgrades = forecast
                    .upgrades
                    .into_iter()
                    .map(|(k, (_, v))| (k, v))
                    .collect();
                view.prompt_shown = true;
                out.flush()?;
            }
            let mut child = std::process::Command::new(&step.program)
                .args(self.args(step))
                .stdout(Stdio::piped())
                .spawn()
                .with_context(|| format!("Lancement de {label}"))?;
            view.report = std::mem::take(session);
            view.report.record(label);
            let stdout = child.stdout.take().context("Sortie indisponible")?;
            let read = stream(stdout, &mut view, &mut out);
            let status = child.wait()?;
            reboot |= view.reboot;
            view.report.reboot = reboot;
            if tool == Tool::Upgrade && !view.upgrades.is_empty() {
                if let Some(db) = super::debian::Installed::read() {
                    view.report.confirmed = Some(db.count(&view.upgrades, &mut view.report));
                } else if status.success() && !view.configured.is_empty() {
                    view.report.confirmed = Some(view.configured.len());
                }
            }
            *session = std::mem::take(&mut view.report);
            read?;
            view.finish(&mut out)?;
            if tool == Tool::Upgrade && session.planned.is_some() {
                writeln!(out, "  ╱ {}", session.balance())?;
            }
            if !status.success() {
                writeln!(
                    out,
                    "  {}  {label}",
                    paint("✗ Interrompu", Ink::Error, color)
                )?;
                if reboot {
                    restart(&mut out, color)?;
                }
            }
            ensure!(status.success(), "{label} a échoué ({status})");
            *completed += 1;
        }
        writeln!(
            out,
            "\n  {}  ·  {total}/{total}  ·  {} s",
            paint("✓ Terminé", Ink::Success, color),
            start.elapsed().as_secs()
        )?;
        if reboot {
            restart(&mut out, color)?;
        }
        Ok(())
    }
}

fn restart(out: &mut impl Write, color: Option<Theme>) -> io::Result<()> {
    writeln!(
        out,
        "  {}  Enregistrez votre travail avant de redémarrer.",
        paint("! Redémarrage signalé", Ink::Badge, color)
    )
}

#[derive(Default, Clone, Copy)]
enum Group {
    Upgrade,
    Held,
    Remove,
    #[default]
    Other,
}

#[derive(Default)]
struct View {
    theme: Option<Theme>,
    report: Report,
    apt: bool,
    group: Group,
    waiting: bool,
    prompt_shown: bool,
    removing: usize,
    upgrades: std::collections::BTreeMap<String, String>,
    configured: std::collections::BTreeSet<String>,
    permissions: bool,
    table: bool,
    sample: Vec<String>,
    listed: usize,
    repo: usize,
    live: bool,
    last: Option<Instant>,
    reboot: bool,
    updated: usize,
}

impl View {
    fn new(theme: Option<Theme>) -> Self {
        Self {
            theme,
            ..Default::default()
        }
    }
    fn clear(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.live {
            write!(out, "\r\x1b[2K")?;
            self.live = false;
        }
        Ok(())
    }

    fn detail(&mut self, out: &mut impl Write, text: &str) -> io::Result<()> {
        self.clear(out)?;
        writeln!(out, "   {}  {text}", paint("│", Ink::Accent, self.theme))
    }

    fn activity(&mut self, out: &mut impl Write, phase: &str, name: &str) -> io::Result<()> {
        if self.report.calm || self.waiting {
            return Ok(());
        }
        let now = Instant::now();
        if self.live
            && self
                .last
                .is_some_and(|t| now.duration_since(t) < Duration::from_millis(100))
        {
            return Ok(());
        }
        self.last = Some(now);
        let width = crossterm::terminal::size().map_or(72, |s| usize::from(s.0));
        let name: String = name
            .chars()
            .scan(
                width.saturating_sub(phase.chars().count() + 10),
                |left, c| {
                    *left = left.checked_sub(if c.is_ascii() { 1 } else { 2 })?;
                    Some(c)
                },
            )
            .collect();
        write!(
            out,
            "\r\x1b[2K   {}  {name}",
            paint(format!("› {phase}"), Ink::Accent, self.theme)
        )?;
        self.live = true;
        out.flush()
    }

    fn end_table(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.listed > 0 {
            let names = self.sample.join(" · ");
            let extra = self.listed.saturating_sub(self.sample.len());
            let suffix = if extra > 0 {
                format!("  + {extra} autre{}", if extra > 1 { "s" } else { "" })
            } else {
                String::new()
            };
            let title = match self.group {
                Group::Upgrade => "Versions",
                Group::Held => "En attente",
                Group::Remove => "Suppressions prévues",
                Group::Other => "Paquets",
            };
            self.detail(out, &format!("{title}   {names}{suffix}"))?;
        }
        self.listed = 0;
        self.sample.clear();
        self.table = false;
        self.group = Group::Other;
        Ok(())
    }

    fn end_sources(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.repo > 0 {
            self.detail(out, &format!("Sources inchangées  ·  {}", self.repo))?;
            self.repo = 0;
        }
        Ok(())
    }

    fn finish(&mut self, out: &mut impl Write) -> io::Result<()> {
        self.clear(out)?;
        self.end_table(out)?;
        self.end_sources(out)?;
        if self.updated > 0 {
            self.detail(out, &format!("Paquets configurés  ·  {}", self.updated))?;
        }
        out.flush()
    }

    fn prompt(&mut self, out: &mut impl Write) -> io::Result<()> {
        self.clear(out)?;
        if !self.prompt_shown
            && (self.report.planned.is_some()
                || self.report.removed > 0
                || self.report.withheld > 0)
        {
            let counts = [
                format!(
                    "{} mises à jour",
                    self.report
                        .planned
                        .map_or_else(|| "—".into(), |v| v.to_string())
                ),
                format!("{} retenus", self.report.withheld),
                format!("{} retraits", self.report.removed),
            ];
            let gap = if crossterm::terminal::size().is_ok_and(|(w, _)| w < 60) {
                "\n     "
            } else {
                "  ·  "
            };
            writeln!(out, "  ╱ Prévu  {}", counts.join(gap))?;
            self.prompt_shown = true;
        }
        self.waiting = true;
        writeln!(
            out,
            "  {}",
            paint("À toi de répondre", Ink::Badge, self.theme)
        )
    }
    fn line(&mut self, raw: &str, out: &mut impl Write) -> io::Result<()> {
        let line = raw.trim();
        if line.is_empty() {
            return self.end_table(out);
        }
        let lower = line.to_lowercase();
        self.report.record(line);
        self.waiting = false;
        self.reboot |= report::reboot_signal(line);
        if self.permissions && !line.contains('?') {
            let mut meanings = Vec::new();
            for (key, meaning) in [
                ("network", "réseau et Internet"),
                ("filesystems", "accès aux fichiers indiqués"),
                ("file access", "accès aux fichiers indiqués"),
                ("ipc", "mémoire partagée entre applications"),
                ("dbus", "communication entre applications"),
                ("bus access", "communication entre applications"),
            ] {
                if lower.contains(key) {
                    meanings.push(meaning);
                }
            }
            if !meanings.is_empty() {
                self.detail(out, line)?;
                return self.detail(out, &format!("↳ {}", meanings.join(" · ")));
            }
        }
        if lower.ends_with(" permissions:") || lower.starts_with("permissions pour ") {
            self.permissions = true;
        }
        if let Some((app, runtime)) = line.split_once(" runtime is required by ") {
            self.detail(out, line)?;
            return self.detail(out, &format!("{runtime}\n     ↳ {app} · dépendance"));
        }
        if let Some((app, dependency)) = line.split_once(" requires runtime ") {
            self.detail(out, line)?;
            return self.detail(
                out,
                &format!("{app}\n     ↳ {dependency} · environnement requis"),
            );
        }
        if line.contains('?')
            || line.ends_with("]:")
            || lower.contains("error:")
            || lower.contains("erreur")
            || lower.contains("warning:")
            || lower.contains("avertissement")
            || lower.contains("redémarrage")
        {
            self.end_table(out)?;
            self.end_sources(out)?;
            self.clear(out)?;
            if line.contains('?') || line.ends_with("]:") {
                self.prompt(out)?;
            }
            writeln!(
                out,
                "  {}  {line}",
                paint(
                    if line.contains('?') { "?" } else { "!" },
                    Ink::Badge,
                    self.theme
                )
            )?;
            return out.flush();
        }
        if self.apt {
            for prefix in [
                "Setting up ",
                "Paramétrage de ",
                "Unpacking ",
                "Dépaquetage de ",
            ] {
                if let Some(rest) = line.strip_prefix(prefix)
                    && let Some(pkg) = rest.split_whitespace().next()
                {
                    let configured = matches!(prefix, "Setting up " | "Paramétrage de ");
                    if configured
                        && let Some(version) = self.upgrades.get(pkg)
                        && rest.contains(&format!("({version})"))
                    {
                        self.configured.insert(pkg.to_string());
                    }
                    return self.activity(
                        out,
                        if configured {
                            "Configuration"
                        } else {
                            "Déballage"
                        },
                        pkg,
                    );
                }
            }
            if line.starts_with("Hit:") || line.starts_with("Atteint :") {
                self.repo += 1;
                return Ok(());
            }
            if line.starts_with("Get:") || line.starts_with("Réception de :") {
                return self.activity(out, "Téléchargement", line);
            }
        }
        if self.repo > 0 && line == "InRelease" {
            return Ok(());
        }
        if lower.starts_with("aucun changement :") || lower.starts_with("no change:") {
            self.repo += 1;
            return Ok(());
        }
        if lower.starts_with("récupéré 0 bytes")
            || lower.starts_with("fetched 0 bytes")
            || line
                .chars()
                .all(|c| matches!(c, '=' | '─' | '╭' | '╰' | '╮' | '╯'))
        {
            return Ok(());
        }
        self.end_sources(out)?;
        if let Some((n, rest)) = line.split_once(' ')
            && n.parse::<u32>().is_ok()
            && (rest.starts_with("paquets peuvent être mis à jour")
                || rest.starts_with("packages can be upgraded"))
        {
            return self.detail(
                out,
                &format!(
                    "{}  mises à jour disponibles",
                    paint(n, Ink::Accent, self.theme)
                ),
            );
        }
        let group = match lower.as_str() {
            "mise à niveau en cours" | "upgrading" => Some(Group::Upgrade),
            "retenu, ne sera pas mis à niveau" | "kept back, will not be upgraded" => {
                Some(Group::Held)
            }
            "auto-suppression en cours" | "auto-removing" | "removing" | "suppression en cours" => {
                Some(Group::Remove)
            }
            _ => None,
        };
        if let Some(group) = group {
            self.end_table(out)?;
            self.group = group;
            return Ok(());
        }
        if !matches!(self.group, Group::Other)
            && (lower.starts_with("paquet:") || lower.starts_with("package:"))
        {
            self.table = true;
            return Ok(());
        }
        if self.table {
            let fields: Vec<_> = line.split_whitespace().collect();
            if self.listed > 0
                && fields.len() <= 2
                && fields.iter().all(|f| f.bytes().all(|c| c.is_ascii_digit()))
            {
                // Nala wraps long versions into numeric continuation rows.
                return Ok(());
            }
            // Hide only well-formed version rows. Never fold a removal into a count.
            if let [name, old, new, ..] = fields.as_slice()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".+:-_".contains(&b))
                && old.starts_with(|c: char| c.is_ascii_digit())
            {
                match self.group {
                    Group::Remove => {
                        self.removing += 1;
                        self.report.removed = self.removing;
                        if self.removing == 1 {
                            self.detail(out, "Suppressions prévues · vérifier chaque ligne")?;
                        }
                        return self.detail(
                            out,
                            &format!(
                                "{}  {line}",
                                paint("− Retrait prévu", Ink::Error, self.theme)
                            ),
                        );
                    }
                    Group::Upgrade if new.starts_with(|c: char| c.is_ascii_digit()) => {
                        self.listed += 1;
                        self.upgrades.insert(name.to_string(), new.to_string());
                        self.report.planned = Some(self.upgrades.len());
                        if self.sample.is_empty() {
                            let new = report::change(
                                old,
                                new,
                                self.theme.is_some_and(Theme::allows_color),
                            );
                            self.sample.push(format!("{name}  {old} → {new}"));
                        }
                        return Ok(());
                    }
                    Group::Held => {
                        self.listed += 1;
                        self.report.withheld += 1;
                        let why = line
                            .split_once("Reason:")
                            .or_else(|| line.split_once("Motif :"))
                            .map_or("motif inconnu", |(_, v)| v.trim());
                        self.report.hold(name, why);
                        if self.sample.len() < 3 {
                            self.sample.push(name.to_string());
                        }
                        return Ok(());
                    }
                    _ => {}
                }
            }
            self.end_table(out)?;
        }
        if matches!(lower.as_str(), "résumé" | "summary") {
            return self.detail(
                out,
                &paint("Plan de Nala", Ink::Accent, self.theme).to_string(),
            );
        }
        if let Some((left, unit)) = lower.rsplit_once(' ')
            && matches!(unit, "paquets" | "paquet" | "packages" | "package")
            && let Some((title, count)) = left.trim().rsplit_once(' ')
            && count.parse::<u32>().is_ok()
        {
            if let Ok(n) = count.parse::<usize>() {
                match title.trim() {
                    "mettre à niveau" | "upgrade" => self.report.planned = Some(n),
                    "retenu" | "kept back" => self.report.withheld = n,
                    "auto-suppression" | "auto-remove" | "remove" | "supprimer" => {
                        self.report.removed = self.report.removed.max(n)
                    }
                    _ => {}
                }
            }
            let (action, ink) = match title.trim() {
                "mettre à niveau" | "upgrade" => ("à mettre à jour", Ink::Success),
                "retenu" | "kept back" => ("retenus", Ink::Accent),
                "auto-suppression" | "auto-remove" => ("à retirer automatiquement", Ink::Error),
                _ => return self.detail(out, line),
            };
            return self.detail(
                out,
                &format!(
                    "{}  {action}",
                    paint(format!("{count:>4}"), ink, self.theme)
                ),
            );
        }
        // Preserve notices and unknown output. These routine lines describe
        // progress already reflected in the current package or phase.
        if [
            "Installing new version of config file ",
            "Leaving 'diversion of ",
            "Adding 'diversion of ",
            "Suppression : 'diversion of ",
            "locales-all installed, skipping locales generation",
            "Current default time zone:",
            "Local time is now:",
            "Universal Time is now:",
            "Run 'dpkg-reconfigure tzdata' if you wish to change it.",
            "Found background image:",
            "Found linux image:",
            "Found initrd image:",
            "Adding boot menu entry for UEFI",
            "Generating grub configuration file",
            "update-initramfs: Generating ",
        ]
        .iter()
        .any(|prefix| line.starts_with(prefix))
        {
            return self.activity(out, "Système", line);
        }
        if matches!(
            line,
            "done." | "done" | "Installation finished. No error reported." | "Avis :"
        ) {
            return Ok(());
        }
        if let Some((phase, item)) = line.split_once(':') {
            let phase = match phase.trim() {
                "Déballage" | "Unpacking" => Some("Déballage"),
                "Configuration" | "Setting up" => Some("Configuration"),
                "Traitement" | "Processing" => Some("Finalisation"),
                _ => None,
            };
            if let Some(phase) = phase
                && let Some(pkg) = item.split_whitespace().next()
                && (item.contains('(') || item.contains("triggers for"))
            {
                if phase == "Configuration" {
                    self.updated += 1;
                    if let Some(version) = self.upgrades.get(pkg)
                        && item.contains(&format!("({version})"))
                    {
                        self.configured.insert(pkg.to_owned());
                    }
                }
                return self.activity(out, phase, pkg);
            }
        }
        if line.starts_with("│✔ Exécution de dpkg") || line.starts_with("│✔ Running dpkg")
        {
            return Ok(());
        }
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.starts_with(&["ID", "Branch", "Op", "Remote", "Download"]) {
            return self.detail(
                out,
                &paint("Composants Flatpak", Ink::Accent, self.theme).to_string(),
            );
        }
        if let [index, mark, id, branch, op, source, rest @ ..] = fields.as_slice()
            && index.ends_with('.')
            && mark.starts_with('[')
            && mark.ends_with(']')
            && id.contains('.')
        {
            return self.detail(
                out,
                &format!(
                    "{mark}  {id}  ·  {branch}  ·  {op}  ·  {source}  {}",
                    rest.join(" ")
                ),
            );
        }
        match line {
            "Nothing to do." | "Rien à faire." => self.detail(out, "Déjà à jour"),
            "Looking for updates…" | "Looking for matches…" => {
                self.activity(out, "Recherche", "Flatpak")
            }
            "Terminé avec succès" | "Finished Successfully" => self.clear(out),
            _ if line.ends_with(" permissions:") => self.detail(
                out,
                &format!(
                    "{}  {}",
                    paint("Autorisations", Ink::Badge, self.theme),
                    line.trim_end_matches(" permissions:")
                ),
            ),
            _ if (line.starts_with("Installing ")
                || line.starts_with("Updating ")
                || line.starts_with("Installation "))
                && line.contains('%') =>
            {
                let text = line
                    .split_whitespace()
                    .filter(|s| !s.contains('█') && !s.contains('░'))
                    .collect::<Vec<_>>()
                    .join(" ");
                if let Some(data) = report::transfer(&text) {
                    let name = text
                        .split_whitespace()
                        .find(|f| {
                            f.contains('.') && f.chars().next().is_some_and(char::is_alphabetic)
                        })
                        .unwrap_or("Flatpak");
                    return self.activity(out, name, data);
                }
                self.activity(out, "Flatpak", &text)
            }
            _ => self.detail(out, line),
        }
    }
}

fn clean(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|c| !c.is_control() || *c == '\t')
        .collect()
}

// A manager can wait for input without printing a newline. Forward partial
// prompts after a short silence even if the language or prompt is unknown.
fn stream(mut input: impl Read + Send, view: &mut View, out: &mut impl Write) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(8);
    thread::scope(|scope| {
        let reader = thread::Builder::new().spawn_scoped(scope, move || -> io::Result<()> {
            let mut bytes = [0; 4096];
            loop {
                let count = input.read(&mut bytes)?;
                if count == 0 || tx.send(bytes[..count].to_vec()).is_err() {
                    return Ok(());
                }
            }
        })?;
        let mut buf = Vec::new();
        let mut active = Instant::now();
        let mut last_idle = 0;
        let result = (|| -> io::Result<()> {
            loop {
                match rx.recv_timeout(Duration::from_millis(120)) {
                    Ok(bytes) => {
                        active = Instant::now();
                        last_idle = 0;
                        for byte in bytes {
                            if matches!(byte, b'\r' | b'\n') || buf.len() >= 16384 {
                                view.line(&clean(&buf), out)?;
                                buf.clear();
                            }
                            if !matches!(byte, b'\r' | b'\n') {
                                buf.push(byte);
                            }
                        }
                    }
                    Err(RecvTimeoutError::Timeout) if !buf.is_empty() => {
                        view.end_table(out)?;
                        view.end_sources(out)?;
                        view.clear(out)?;
                        let text = clean(&buf);
                        if text.contains('?') || text.trim_end().ends_with("]:") {
                            view.prompt(out)?;
                        }
                        view.waiting = true;
                        write!(
                            out,
                            "  {}  {}",
                            paint("›", Ink::Accent, view.theme),
                            clean(&buf)
                        )?;
                        out.flush()?;
                        buf.clear();
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        let elapsed = active.elapsed().as_secs();
                        if elapsed >= 5 && last_idle != elapsed && view.live && !view.waiting {
                            view.activity(
                                out,
                                "Dernière activité",
                                &format!("il y a {elapsed} s"),
                            )?;
                            last_idle = elapsed;
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => {
                        if !buf.is_empty() {
                            view.line(&clean(&buf), out)?;
                        }
                        return Ok(());
                    }
                }
            }
        })();
        drop(rx);
        reader
            .join()
            .map_err(|_| io::Error::other("Lecture interrompue"))??;
        result
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::Packages,
        modules::pkg::update_plan,
        os::{Host, Platform},
    };
    #[test]
    fn sudo_and_flatpak_keep_dry_run_and_verbose() -> Result<()> {
        let host = Host::fixture(Platform::Debian, &["sudo", "nala", "flatpak"]);
        let mut plan = update_plan(&host, &Packages::default())?;
        assert!(plan.compact_linux());
        assert_eq!(plan.step_count(), 3);
        plan.toggle(PlanOption::Secondary);
        assert_eq!(plan.step_count(), 2);
        plan.toggle(PlanOption::Simulation);
        assert!(plan.run_linux(Theme::Mono, &mut 0).is_err());
        plan.toggle(PlanOption::Verbose);
        assert!(!plan.compact_linux());
        Ok(())
    }

    fn render(input: &str) -> Result<String> {
        let mut view = View::new(None);
        let mut output = vec![];
        stream(input.as_bytes(), &mut view, &mut output)?;
        view.finish(&mut output)?;
        Ok(String::from_utf8(output)?)
    }

    #[test]
    fn preserves_prompts_warnings_and_removals() -> Result<()> {
        let result = render(
            "Mise à niveau en cours\nPaquet: Ancienne Version: Nouvelle Version:\nfoo 1.0 2.0 1 KB\n         1   2\nbar 3.1 3.2 1 KB\n\nAuto-Suppression en cours\nPaquet: Version: Taille:\nunwanted 1.1 24 KB\n\nRésumé\nMettre à niveau  2 Paquets\nRetenu  1 Paquet\nAuto-Suppression  1 Paquet\nAvertissement : vérifiez la liste\nVoulez-vous continuer ? [O/n] ",
        )?;
        for term in [
            "foo  1.0 → 2.0",
            "1 autre",
            "unwanted",
            "retenus",
            "à retirer",
            "Avertissement",
            "[O/n]",
        ] {
            assert!(result.contains(term), "{result}");
        }
        assert!(!result.contains("Ancienne Version"));
        assert!(
            render(
                "org.example.Office permissions:\nnetwork ipc\nDo you want to install it? [Y/n]: "
            )?
            .contains("network ipc")
        );
        Ok(())
    }
}

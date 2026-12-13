//! Translate Homebrew and mas output into a small, bounded progress report.
use super::{Step, UpdatePlan};
use anyhow::{Context, Result, anyhow, ensure};
use std::{
    io::{self, BufRead, BufReader, Read},
    sync::mpsc::{self, SyncSender},
    thread,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Index,
    Packages,
    Cache,
    Store,
}

#[derive(Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub current: bool,
    pub changes: usize,
    pub item: String,
    pub freed: String,
    pub warning: String,
    pub diagnostic: String,
}

impl Report {
    fn observe(&mut self, task: Task, line: &str) -> bool {
        let line = line.trim().trim_start_matches("==> ").trim();
        if line.is_empty() {
            return false;
        }
        if line.starts_with("Error:")
            || line.starts_with("Error ")
            || !self.diagnostic.starts_with("Error")
        {
            self.diagnostic = line.into();
        }
        if line.starts_with("Warning:") {
            self.warning = line.into();
        } else if line.contains("up-to-date") || line.contains("up to date") {
            self.current = true;
        } else if task == Task::Cache
            && let Some(size) = line
                .strip_prefix("This operation has freed approximately ")
                .and_then(|s| s.strip_suffix(" of disk space."))
        {
            self.freed = size.into();
        } else if task == Task::Packages
            && let Some(name) = line.strip_prefix("Upgrading ")
            && !name.ends_with(':')
            && name.split_whitespace().count() == 1
        {
            self.changes += 1;
            self.item = name.into();
            return true;
        } else if task == Task::Packages
            && !self.item.is_empty()
            && let [from, "->", to, ..] = line.split_whitespace().collect::<Vec<_>>().as_slice()
            && !self.item.contains(' ')
        {
            self.item.push_str(&format!("  {from} → {to}"));
            return true;
        } else if task == Task::Store
            && let Some(name) = line.strip_prefix("Installed ")
        {
            self.changes += 1;
            self.item = name.into();
            return true;
        }
        false
    }
}

pub enum Event {
    Start(usize),
    Log(String),
    Idle(u64),
    Item(usize, String),
    End(usize, Report, Option<String>),
}

fn execute(step: &Step, task: Task, index: usize, tx: &SyncSender<Event>) -> Result<()> {
    let _ = tx.send(Event::Start(index));
    let mut report = Report::default();
    let result = (|| -> Result<()> {
        let (reader, writer) = io::pipe()?;
        // Drop the Command and both parent-side writers before reading to EOF.
        let mut child = step
            .command()
            .stdout(writer.try_clone()?)
            .stderr(writer)
            .spawn()
            .with_context(|| format!("Lancement de {}", step.program.display()))?;
        let read = (|| -> io::Result<()> {
            let mut reader = BufReader::new(reader);
            let mut buf = Vec::new();
            while (&mut reader).take(8192).read_until(b'\n', &mut buf)? != 0 {
                let text: String = String::from_utf8_lossy(&buf)
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(512)
                    .collect();
                let _ = tx.send(Event::Log(text.clone()));
                if report.observe(task, &text) {
                    let _ = tx.send(Event::Item(index, report.item.clone()));
                }
                buf.clear();
            }
            Ok(())
        })();
        let status = child.wait()?;
        read?;
        ensure!(status.success(), "{} ({status})", step.label);
        Ok(())
    })();
    let error = result.as_ref().err().map(|err| format!("{err:#}"));
    let _ = tx.send(Event::End(index, report, error));
    result
}

impl UpdatePlan {
    pub fn mac_tasks(&self) -> Option<Vec<Task>> {
        let first = self.steps.first()?;
        if first.program.file_name()? != "brew" || first.args.first()? != "update" {
            return None;
        }
        self.planned()
            .map(|step| {
                match (
                    step.program.file_name()?.to_str()?,
                    step.args.first()?.to_str()?,
                ) {
                    ("brew", "update") => Some(Task::Index),
                    ("brew", "upgrade") => Some(Task::Packages),
                    ("brew", "cleanup") => Some(Task::Cache),
                    ("mas", "upgrade") => Some(Task::Store),
                    _ => None,
                }
            })
            .collect()
    }

    pub fn run_mac(&self, parallel: bool, mut receive: impl FnMut(Event)) -> Result<()> {
        let tasks = self.mac_tasks().context("Plan macOS invalide")?;
        let steps: Vec<_> = self.planned().zip(tasks).collect();
        let (tx, rx) = mpsc::sync_channel(16);
        thread::scope(|scope| {
            let worker = thread::Builder::new().spawn_scoped(scope, move || {
                let run = |i: usize| execute(steps[i].0, steps[i].1, i, &tx);
                run(0)?;
                let last = steps.len() - 1;
                if parallel && self.parallel_tail && steps[last].1 == Task::Store {
                    return thread::scope(|group| {
                        let store = thread::Builder::new().spawn_scoped(group, || run(last))?;
                        let brew = (1..last).try_for_each(run);
                        let store = store
                            .join()
                            .map_err(|_| anyhow!("Mac App Store interrompu"))?;
                        brew.and(store)
                    });
                }
                (1..steps.len()).try_for_each(run)
            })?;
            let mut last = std::time::Instant::now();
            loop {
                match rx.recv_timeout(std::time::Duration::from_secs(1)) {
                    Ok(event) => {
                        last = std::time::Instant::now();
                        receive(event);
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) if last.elapsed().as_secs() >= 5 => {
                        receive(Event::Idle(last.elapsed().as_secs()))
                    }
                    _ => {}
                }
            }
            worker
                .join()
                .map_err(|_| anyhow!("Mise à jour interrompue"))?
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::Packages,
        modules::pkg::{PlanOption, update_plan},
        os::{Host, Platform},
    };

    #[test]
    fn report_uses_individual_upgrades_only() {
        let mut report = Report::default();
        for line in [
            "==> Upgrading 2 outdated packages:",
            "git 1 -> 2",
            "==> Upgrading git",
            "  1 -> 2",
        ] {
            report.observe(Task::Packages, line);
        }
        assert_eq!(report.changes, 1);
        assert_eq!(report.item, "git  1 → 2");
        report.observe(
            Task::Cache,
            "==> This operation has freed approximately 61.3MB of disk space.",
        );
        assert_eq!(report.freed, "61.3MB");
        report.observe(Task::Store, "==> Installed Pages (15.1)");
        assert_eq!(report.item, "Pages (15.1)");
        report.observe(Task::Index, "Already up-to-date.");
        assert!(report.current);
        report.observe(Task::Index, "Error: offline");
        report.observe(Task::Index, "Try again");
        assert_eq!(report.diagnostic, "Error: offline");
    }

    #[test]
    fn honors_selected_tasks() -> Result<()> {
        let mut plan = update_plan(
            &Host::fixture(Platform::MacOS, &["brew", "mas"]),
            &Packages::default(),
        )?;
        assert!(!plan.enabled(PlanOption::Verbose));
        assert_eq!(plan.mac_tasks().unwrap().len(), 4);
        plan.toggle(PlanOption::Secondary);
        plan.toggle(PlanOption::Cleanup);
        assert!(
            plan.mac_tasks()
                .is_some_and(|t| t == [Task::Index, Task::Packages])
        );
        let windows = update_plan(
            &Host::fixture(Platform::Windows, &["winget"]),
            &Packages::default(),
        )?;
        assert!(windows.compact_upgrade());
        Ok(())
    }
}

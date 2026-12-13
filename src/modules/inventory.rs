//! Local read-only catalogue comparison. No imported identifier enters a command.
use super::catalog::{APPS, Source};
use crate::os::{Host, Platform};
use std::{
    collections::BTreeSet,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver},
};
pub fn inspect(host: &Host) -> Receiver<BTreeSet<String>> {
    let (tx, rx) = mpsc::channel();
    let mut checks = vec![];
    let mut add = |name: &str, args: &[&str], kind: u8| {
        if let Some(path) = host.tool(name) {
            checks.push((
                path.to_owned(),
                args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                kind,
            ));
        }
    };
    match host.platform {
        Platform::Windows => add(
            "winget",
            &["list", "--source", "winget", "--disable-interactivity"],
            0,
        ),
        Platform::MacOS => {
            add("brew", &["list", "--cask", "-1"], 1);
            add("brew", &["list", "--formula", "-1"], 2);
        }
        _ => {
            add("flatpak", &["list", "--app", "--columns=application"], 3);
            add("pacman", &["-Qq"], 4);
            add("rpm", &["-qa", "--qf", "%{NAME}\n"], 4);
            add(
                "dpkg-query",
                &["-W", "-f=${db:Status-Abbrev} ${Package}\\n"],
                5,
            );
        }
    }
    let ids = APPS
        .iter()
        .filter_map(|a| {
            let (kind, id) = match a.source(host).ok()? {
                Source::Winget(id) => (0, id),
                Source::Cask(id) => (1, id),
                Source::Formula(id) => (2, id),
                Source::Flatpak(id) => (3, id),
                Source::Native(id) => (4, id),
            };
            Some((kind, id, a.id))
        })
        .collect::<Vec<_>>();
    let _ = std::thread::Builder::new()
        .name("sayf-inventory".into())
        .spawn(move || {
            let mut installed = BTreeSet::new();
            for (path, args, kind) in checks {
                if let Ok(data) = Command::new(path)
                    .args(args)
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output()
                    && data.status.success()
                {
                    let listing = String::from_utf8_lossy(&data.stdout);
                    for &(k, id, stable) in &ids {
                        if (kind == k || kind == 5 && k == 4)
                            && listing.lines().any(|l| {
                                if kind == 5 {
                                    l.starts_with("ii ") && l.split_whitespace().nth(1) == Some(id)
                                } else if kind == 0 {
                                    l.split_whitespace().any(|s| s.eq_ignore_ascii_case(id))
                                } else {
                                    l.trim() == id
                                }
                            })
                        {
                            installed.insert(stable.to_owned());
                        }
                    }
                }
            }
            let _ = tx.send(installed);
        });
    rx
}

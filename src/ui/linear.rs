//! A plain, sequential menu. Never read a confirmation from a pipe.
use crate::{
    config::Config,
    modules::{pkg, sys},
    os::Host,
};
use anyhow::{Result, ensure};
use std::io::{self, IsTerminal, Write};

fn ask(label: &str) -> Result<String> {
    print!("{label} ");
    io::stdout().flush()?;
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        return Ok("0".into());
    }
    Ok(line.trim().to_owned())
}
pub fn run(host: &Host, config: &Config) -> Result<()> {
    let tty = io::stdin().is_terminal() && io::stdout().is_terminal();
    loop {
        println!(
            "Sayf\n1. Mettre à jour\n2. Installer\n3. Supprimer\n4. État du système\n0. Quitter"
        );
        if !tty {
            return Ok(());
        }
        let choice = ask("Numéro ?")?;
        match choice.as_str() {
            "0" | "q" => return Ok(()),
            "4" if config.modules.sys => {
                let mut monitor = sys::Monitor::new();
                std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
                monitor.sample().write(config.lang, io::stdout())?;
            }
            "1" | "2" | "3" if config.modules.pkg => {
                let plan = if choice == "1" {
                    pkg::update_plan(host, &config.packages)
                } else {
                    let input =
                        ask("Noms des paquets, séparés par des espaces. Entrée pour annuler.")?;
                    if input.is_empty() || input == "0" {
                        continue;
                    }
                    let packages = input
                        .split_whitespace()
                        .map(str::to_string)
                        .collect::<Vec<_>>();
                    pkg::change_plan(
                        host,
                        if choice == "2" {
                            pkg::Change::Install
                        } else {
                            pkg::Change::Remove
                        },
                        &packages,
                    )
                };
                match plan {
                    Err(e) => println!("{e:#}"),
                    Ok(plan) => {
                        println!("{}\n{}", plan.rights(), plan.preview());
                        if ask("Lancer ces commandes ? Écrire oui pour confirmer.")? == "oui" {
                            ensure!(io::stdin().is_terminal(), "Terminal requis");
                            let session = crate::modules::history::Session::begin(plan.operation());
                            let refresh = plan.check_sayf(false);
                            let result = plan
                                .manager_ready()
                                .and_then(|_| plan.run(false, true, crate::config::Theme::Mono))
                                .and(refresh.map(|_| ()));
                            if let Some(record) = session {
                                record.finish(result.is_ok());
                            }
                            result?;
                        }
                    }
                }
            }
            _ => println!("Choix indisponible. Tapez 0 pour quitter."),
        }
    }
}

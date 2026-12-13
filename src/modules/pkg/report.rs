use std::collections::VecDeque;
#[derive(Default)]
pub struct Report {
    pub lines: VecDeque<String>,
    pub held: VecDeque<String>,
    pub planned: Option<usize>,
    pub confirmed: Option<usize>,
    pub removed: usize,
    pub withheld: usize,
    pub reboot: bool,
    pub warning: bool,
    pub manager: String,
    pub done: usize,
    pub total: usize,
    pub seconds: u64,
    pub calm: bool,
    pub sayf: Option<&'static str>,
}
fn put(q: &mut VecDeque<String>, line: &str) {
    if q.len() >= 1200 {
        q.pop_front();
    }
    q.push_back(line.chars().filter(|c| !c.is_control()).take(512).collect())
}
impl Report {
    pub fn record(&mut self, line: &str) {
        let s = line.to_lowercase();
        if s.contains("warning")
            || s.contains("avertissement")
            || s.contains("échec")
            || s.contains("erreur")
        {
            self.warning = true;
        }
        if [
            "password",
            "mot de passe",
            "secret",
            "token",
            "jeton",
            "authorization",
            "bearer ",
            "api_key",
            "://",
            "credential",
        ]
        .iter()
        .any(|w| s.contains(w))
        {
            return;
        }
        put(&mut self.lines, line);
    }
    pub fn hold(&mut self, name: &str, why: &str) {
        put(&mut self.held, &format!("{name} · {why}"));
    }
    pub fn balance(&self) -> String {
        let number = |n: Option<usize>| n.map_or_else(|| "—".into(), |v| v.to_string());
        let delta = self
            .planned
            .zip(self.confirmed)
            .and_then(|(p, c)| p.checked_sub(c));
        format!(
            "{} prévues · {} confirmées · {} à vérifier",
            number(self.planned),
            number(self.confirmed),
            number(delta)
        )
    }
    pub fn receipt(&self) -> String {
        if self.total == 0 {
            return "Aucune opération dans cette session.".into();
        }
        let mut lines = vec![
            format!(
                "SAYF  /  {}\n{} s  ·  {}/{} étapes réussies",
                self.manager, self.seconds, self.done, self.total
            ),
            self.balance(),
            format!(
                "{} retenus · {} retraits prévus",
                self.withheld, self.removed
            ),
        ];
        if let Some(message) = self.sayf {
            lines.push(message.into());
        }
        if self.reboot {
            lines.push("Redémarrage signalé. Enregistrez votre travail.".into());
        }
        if self.warning
            || self.done != self.total
            || self.withheld > 0
            || self.planned.is_some() && self.planned != self.confirmed
        {
            lines.push("À vérifier dans le journal de la session.".into())
        }
        lines.join("\n")
    }
}
pub fn bar(done: usize, total: usize) -> String {
    let n = done.min(total).saturating_mul(12) / total.max(1);
    format!("{}{}", "━".repeat(n), "┄".repeat(12 - n))
}
pub fn advice(message: &str) -> &'static str {
    let s = message.to_lowercase();
    if [
        "unmet dependencies",
        "conflicts:",
        "dépendances non satisfaites",
        "paquets défectueux",
        "held broken packages",
    ]
    .iter()
    .any(|x| s.contains(x))
    {
        "Conflit de dépendances · vérifiez sf plan et apt-mark showhold avant de réessayer."
    } else if ["could not get lock", "verrou", "another process"]
        .iter()
        .any(|x| s.contains(x))
    {
        "Un autre gestionnaire travaille. Attendez sa fin sans supprimer le verrou."
    } else if [
        "permission denied",
        "accès refusé",
        "access denied",
        "droits insuffisants",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        "Vérifiez les droits demandés auprès de votre administrateur."
    } else if ["network", "réseau", "resolve", "timeout", "connexion"]
        .iter()
        .any(|k| s.contains(k))
    {
        "Vérifiez la connexion et l’accès au dépôt."
    } else if ["lock", "verrou"].iter().any(|k| s.contains(k)) {
        "Attendez la fin de l’autre opération avant de réessayer."
    } else if ["space left", "espace libre", "disk full"]
        .iter()
        .any(|k| s.contains(k))
    {
        "Vérifiez l’espace libre dans le moniteur."
    } else {
        "Consultez le journal ou le mode détaillé avant de réessayer."
    }
}
pub fn change(old: &str, new: &str, color: bool) -> String {
    let prefix = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum::<usize>();
    if !color || prefix == new.len() {
        return new.to_owned();
    }
    format!("{}\x1b[4m{}\x1b[24m", &new[..prefix], &new[prefix..])
}

pub fn reboot_signal(text: &str) -> bool {
    let s = text.to_lowercase();
    ![
        "no reboot",
        "not required",
        "no restart",
        "aucun redémarrage",
        "pas de redémarrage",
        "non requis",
        "pas nécessaire",
        "unnecessary",
    ]
    .iter()
    .any(|k| s.contains(k))
        && [
            "reboot required",
            "please reboot",
            "restart required",
            "reboot is required",
            "redémarrage requis",
            "redémarrage recommandé",
            "redémarrage nécessaire",
            "restart your computer",
        ]
        .iter()
        .any(|k| s.contains(k))
}
pub fn transfer(line: &str) -> Option<&str> {
    static PATTERN: std::sync::LazyLock<Option<regex::Regex>> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)\d+(?:[.,]\d+)?\s*[kmgt]?i?[bo]\s*/\s*\d+(?:[.,]\d+)?\s*[kmgt]?i?[bo](?:\s*(?:·|@|at|à)?\s*\d+(?:[.,]\d+)?\s*[kmgt]?i?[bo]/s)?").ok()
    });
    PATTERN.as_ref()?.find(line).map(|m| m.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_and_private() {
        let mut r = Report::default();
        for i in 0..1600 {
            r.record(&format!("item {i}"));
        }
        r.record("Password: abc");
        r.record("https://example.invalid/?access_token=123");
        assert_eq!(r.lines.len(), 1200);
        assert!(r.lines.iter().all(|l| l.starts_with("item ")));
        assert!(r.balance().contains("— confirmées"));
        r.planned = Some(4);
        r.confirmed = Some(2);
        r.total = 1;
        assert!(r.receipt().contains("2 à vérifier"));
        assert!(!r.receipt().contains("item "));
    }
    #[test]
    fn notices_and_progress() {
        assert!(!reboot_signal("No reboot required"));
        assert!(!reboot_signal("Aucun redémarrage nécessaire"));
        assert!(reboot_signal("Avis : Redémarrage recommandé"));
        assert_eq!(
            transfer("▓▓ 22.7 MB / 55 MB 1.2 MB/s"),
            Some("22.7 MB / 55 MB 1.2 MB/s")
        );
        assert_eq!(change("1.2", "1.3", false), "1.3");
        assert_eq!(change("1.2", "1.3", true), "1.\x1b[4m3\x1b[24m");
    }
}

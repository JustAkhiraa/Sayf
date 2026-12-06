use crate::config::{Lang, VfMode};
use clap::Command;

// Column order follows Lang::ALL. Commands share the same implementation and options.
const NAMES: [(&str, [&str; 10]); 13] = [
    (
        "u",
        [
            "maj",
            "update",
            "actualizar",
            "aktualisieren",
            "aggiorna",
            "تحديث",
            "обновить",
            "atualizar",
            "更新",
            "更新",
        ],
    ),
    (
        "i",
        [
            "inst",
            "install",
            "instalar",
            "installieren",
            "installa",
            "تثبيت",
            "установить",
            "instalar",
            "安装",
            "インストール",
        ],
    ),
    (
        "rm",
        [
            "sup",
            "remove",
            "eliminar",
            "entfernen",
            "rimuovi",
            "إزالة",
            "удалить",
            "remover",
            "移除",
            "削除",
        ],
    ),
    (
        "l",
        [
            "liste",
            "list",
            "listar",
            "auflisten",
            "elenca",
            "قائمة",
            "список",
            "listar",
            "列表",
            "一覧",
        ],
    ),
    (
        "c",
        [
            "lire",
            "read",
            "leer",
            "lesen",
            "leggi",
            "قراءة",
            "читать",
            "ler",
            "读取",
            "読む",
        ],
    ),
    (
        "f",
        [
            "cherch",
            "search",
            "buscar",
            "suchen",
            "cerca",
            "بحث",
            "поиск",
            "buscar",
            "搜索",
            "検索",
        ],
    ),
    (
        "s",
        [
            "sys",
            "monitor",
            "monitor",
            "system",
            "sistema",
            "النظام",
            "монитор",
            "monitor",
            "监视",
            "監視",
        ],
    ),
    (
        "lang",
        [
            "langue",
            "language",
            "idioma",
            "sprache",
            "lingua",
            "اللغة",
            "язык",
            "idioma",
            "语言",
            "言語",
        ],
    ),
    (
        "info",
        [
            "apropos",
            "about",
            "acerca",
            "über",
            "informazioni",
            "معلومات",
            "сведения",
            "sobre",
            "关于",
            "情報",
        ],
    ),
    (
        "doctor",
        [
            "diagnostic",
            "diagnose",
            "diagnóstico",
            "diagnose",
            "diagnosi",
            "تشخيص",
            "диагностика",
            "diagnóstico",
            "诊断",
            "診断",
        ],
    ),
    (
        "theme",
        [
            "thème",
            "theme",
            "tema",
            "design",
            "tema",
            "المظهر",
            "тема",
            "tema",
            "主题",
            "テーマ",
        ],
    ),
    (
        "completions",
        [
            "complétion",
            "completions",
            "completar",
            "vervollständigung",
            "completamento",
            "إكمال",
            "дополнение",
            "completar",
            "补全",
            "補完",
        ],
    ),
    (
        "ask",
        [
            "assistant",
            "ask",
            "preguntar",
            "fragen",
            "chiedi",
            "اسأل",
            "спросить",
            "perguntar",
            "询问",
            "質問",
        ],
    ),
];

const HELP_NAMES: [&str; 10] = [
    "aide",
    "help",
    "ayuda",
    "hilfe",
    "aiuto",
    "مساعدة",
    "справка",
    "ajuda",
    "帮助",
    "ヘルプ",
];

pub fn help_name(lang: Lang) -> &'static str {
    HELP_NAMES[lang as usize]
}

fn strict_french(native: &str, mode: VfMode) -> bool {
    mode == VfMode::Strict
        && matches!(
            native,
            "u" | "i" | "rm" | "l" | "c" | "f" | "s" | "lang" | "info"
        )
}

pub fn required_french(native: &str, mode: VfMode) -> Option<&'static str> {
    strict_french(native, mode)
        .then(|| NAMES.iter().find(|(name, _)| *name == native).unwrap().1[0])
}

fn aliases(
    native: &str,
    names: &[&'static str; 10],
    lang: Lang,
    mode: VfMode,
) -> [Option<&'static str>; 2] {
    let french = (mode != VfMode::Off).then_some(names[0]);
    let local =
        (lang != Lang::Fr && !strict_french(native, mode) && names[lang as usize] != native)
            .then_some(names[lang as usize]);
    [local, french]
}

pub fn resolve(name: &str, lang: Lang, mode: VfMode) -> Option<&'static str> {
    NAMES.iter().find_map(|(native, names)| {
        aliases(native, names, lang, mode)
            .contains(&Some(name))
            .then_some(*native)
    })
}

pub fn known_alias(name: &str) -> bool {
    NAMES.iter().any(|(_, names)| names.contains(&name))
}

pub fn preferred(native: &'static str, lang: Lang, mode: VfMode) -> &'static str {
    NAMES
        .iter()
        .find(|(key, _)| *key == native)
        .and_then(|(_, names)| {
            aliases(native, names, lang, mode)
                .into_iter()
                .flatten()
                .next()
        })
        .unwrap_or(native)
}

pub fn command_names(
    mut command: Command,
    lang: Lang,
    mode: VfMode,
    help_target: Option<&str>,
) -> Command {
    for (native, names) in NAMES {
        let options = aliases(native, &names, lang, mode);
        if options == [None, None] {
            continue;
        }
        command = command.mut_subcommand(native, |mut subcommand| {
            let display = if strict_french(native, mode) {
                names[0]
            } else {
                options
                    .into_iter()
                    .flatten()
                    .find(|name| Some(*name) == help_target)
                    .unwrap_or(native)
            };
            if display != native {
                subcommand = subcommand.name(display);
                if help_target.is_some() {
                    subcommand = subcommand.alias(native);
                }
            }
            for alias in options
                .into_iter()
                .flatten()
                .filter(|alias| *alias != display)
            {
                subcommand = subcommand.visible_alias(alias);
            }
            subcommand
        });
    }
    command
}

pub const SHELL: &str = r#"
case "$-" in
*i*)

_sayf_vf_actif() {
    case "$(command sf fr 2>/dev/null)" in mixte|strict) return 0 ;; *) return 1 ;; esac
}

sup() { if _sayf_vf_actif; then command rm "$@"; else command sup "$@"; fi; }
copie() { if _sayf_vf_actif; then command cp "$@"; else command copie "$@"; fi; }
deplace() { if _sayf_vf_actif; then command mv "$@"; else command deplace "$@"; fi; }
cree() { if _sayf_vf_actif; then command mkdir "$@"; else command cree "$@"; fi; }
liste() { if _sayf_vf_actif; then command ls "$@"; else command liste "$@"; fi; }
trouve() { if _sayf_vf_actif; then command find "$@"; else command trouve "$@"; fi; }

nala() {
    if ! _sayf_vf_actif; then command nala "$@"; return; fi
    case "${1-}" in
        maj) shift; command nala update && command nala upgrade "$@" ;;
        inst) shift; command nala install "$@" ;;
        sup) shift; command nala remove --autoremove "$@" ;;
        *) command nala "$@" ;;
    esac
}

brew() {
    if ! _sayf_vf_actif; then command brew "$@"; return; fi
    case "${1-}" in
        maj) shift; command brew update && command brew upgrade "$@" ;;
        inst) shift; command brew install "$@" ;;
        sup) shift; command brew uninstall "$@" ;;
        *) command brew "$@" ;;
    esac
}

git() {
    if ! _sayf_vf_actif; then command git "$@"; return; fi
    case "${1-}" in
        etat) shift; command git status "$@" ;;
        ajout) shift; command git add "$@" ;;
        envoi) shift; command git push "$@" ;;
        tirage) shift; command git pull "$@" ;;
        *) command git "$@" ;;
    esac
}
;;
esac
"#;

pub const POWERSHELL: &str = r#"
if ([Environment]::UserInteractive -and -not [Console]::IsInputRedirected) {
    function Test-SayfVf {
        $mode = & sf fr 2>$null
        return $mode -in @('mixte', 'strict')
    }
    function global:git {
        $tool = Get-Command git -CommandType Application -ErrorAction Stop | Select-Object -First 1
        $forward = @($args)
        if ((Test-SayfVf) -and $forward.Count -gt 0) {
            $verbs = @{ etat = 'status'; ajout = 'add'; envoi = 'push'; tirage = 'pull' }
            if ($verbs.ContainsKey($forward[0])) { $forward[0] = $verbs[$forward[0]] }
        }
        & $tool.Source @forward
    }
    function global:sup {
        if (Test-SayfVf) { Remove-Item @args } else { Write-Error 'Mode FR désactivé.' }
    }
    function global:copie {
        if (Test-SayfVf) { Copy-Item @args } else { Write-Error 'Mode FR désactivé.' }
    }
    function global:deplace {
        if (Test-SayfVf) { Move-Item @args } else { Write-Error 'Mode FR désactivé.' }
    }
    function global:cree {
        if (Test-SayfVf) { New-Item @args } else { Write-Error 'Mode FR désactivé.' }
    }
    function global:liste {
        if (Test-SayfVf) { Get-ChildItem @args } else { Write-Error 'Mode FR désactivé.' }
    }
}
"#;

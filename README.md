# Sayf

Sayf rassemble la gestion des paquets, la lecture et la recherche de fichiers et un moniteur système dans une interface de terminal. `sayf` et `sf` exposent les mêmes commandes.

## Installer sur macOS

Avec Homebrew, lancez ces commandes dans le terminal.

```sh
brew tap justakhiraa/sayf https://github.com/JustAkhiraa/Sayf.git
brew install justakhiraa/sayf/sayf
sf --version
```

Homebrew installe `sf` et `sayf` dans son dossier de commandes. Tapez `sf` pour ouvrir le Cockpit.

## Construire et lancer

Si vous utilisez l’archive macOS déjà compilée, extrayez-la, ouvrez un terminal dans son dossier et lancez :

```sh
./sf
```

Les sources sont également incluses. Dans le dossier de développement, le binaire optimisé se trouve dans `target/release/`.

Avec Rust stable installé :

```sh
cargo build --locked --release --bins
./target/release/sf
```

Sous Windows, le binaire est `target\release\sf.exe`. Pour installer les deux noms dans le dossier des binaires Cargo :

```sh
cargo install --locked --path .
```

Avec Cargo, le dossier des binaires doit figurer dans le `PATH` du terminal. Sur macOS et Linux, le chemin par défaut est `~/.cargo/bin`. Vous pouvez vérifier l'installation avec `~/.cargo/bin/sf --version`.

Le gestionnaire de paquets de la plateforme doit déjà être installé et présent dans le `PATH`. Git est facultatif ; sans lui, la liste des fichiers reste utilisable.

## Commandes

| Commande | Fonction |
| --- | --- |
| `sf` | Ouvrir le Cockpit |
| `sf u --dry-run` | Prévisualiser les mises à jour |
| `sf u` | Lancer les mises à jour des paquets |
| `sf i ripgrep fd --dry-run` | Prévisualiser une installation |
| `sf i ripgrep fd` | Installer les paquets |
| `sf rm ripgrep fd --dry-run` | Prévisualiser une suppression |
| `sf rm ripgrep fd` | Supprimer les paquets |
| `sf l [chemin]` | Lister les fichiers ; présentation détaillée dans un terminal |
| `sf l -al [chemin]` | Inclure les fichiers masqués et forcer les détails, y compris dans un pipe |
| `sf l -t [chemin]` | Afficher les fichiers et sous-dossiers en arbre |
| `sf c fichier.rs` | Lire avec numéros de ligne et coloration dans un terminal |
| `sf c --plain fichier` | Copier exactement les octets du fichier |
| `sf c -n --color always fichier.rs` | Forcer les numéros et la coloration dans une redirection |
| `sf f 'motif' [chemin]` | Chercher une expression régulière dans les noms et le contenu |
| `sf f --hidden 'motif' [chemin]` | Inclure les entrées masquées |
| `sf s` | Ouvrir le moniteur CPU, mémoire, disques et réseau |
| `sf s --once` | Écrire un relevé texte unique |
| `sf s --interval 500` | Rafraîchir le moniteur toutes les 500 ms |
| `sf theme` | Afficher le thème actif |
| `sf theme parchment` | Enregistrer le thème clair Papier |
| `sf theme obsidian` | Enregistrer le thème sombre Obsidian |
| `sf lang [code]` | Consulter ou changer la langue de l’interface et de l’aide |
| `sf fr on` | Activer les commandes françaises en mode mixte |
| `sf fr strict` | Exiger les formes françaises pour les commandes concernées |
| `sf ask « voir la RAM »` | Obtenir une suggestion de commande à partir d’une demande |
| `sf info` | Afficher la fiche système et la configuration active |
| `sf doctor` | Diagnostiquer la configuration et prévisualiser le plan de mise à jour |
| `sf doctor --updates` | Consulter les mises à jour disponibles via Homebrew, Nala, pacman, DNF ou WinGet |
| `sf completions zsh` | Générer les complétions pour zsh, bash, fish ou powershell |

`--verbose` / `-v` affiche la sortie des gestionnaires pour `u`, `i` et `rm`. `--dry-run` construit seulement le plan : aucune commande externe lancée, aucune configuration créée, aucun téléchargement ni élévation de privilèges.

La suppression peut inclure les dépendances devenues inutiles selon le gestionnaire (`nala --autoremove`, `pacman -Rs`, `paru -Rs`). Relire le plan avant de l’exécuter.

Sur Arch, Sayf utilise `paru`, `yay` ou `pacman` dans cet ordre. Sur Fedora, il essaie `dnf5` puis `dnf`. Sur macOS, `sf u` inclut `brew cleanup` après la mise à jour. La recherche traite plusieurs fichiers en parallèle. L’ordre des résultats entre les fichiers peut varier.

## Cockpit

Le Cockpit utilise les mêmes moteurs que la CLI. Les touches `↑` et `↓` sélectionnent une fonction. `Entrée`, un chiffre de `1` à `9` ou un clic ouvre une fonction. Depuis le menu, `Ctrl+P` ouvre la palette de recherche des commandes. Le moniteur affiche des jauges et l’historique CPU/RAM quand le terminal est assez large. Les boutons `I` et `F` changent l’intervalle et le filtre.

- Saisir un chemin ou une expression, puis valider avec `Entrée`. Les chemins peuvent contenir des espaces. `Ctrl+U` efface la saisie ; le collage est accepté.
- Dans l’explorateur, `Entrée` ou un clic ouvre un dossier ou un fichier. `Retour arrière` remonte et `A` bascule les fichiers masqués. `D` ouvre le diff Git du fichier sélectionné, `T` l’arborescence et `L` la liste détaillée.
- Dans la recherche, `Tab` sélectionne le champ du dossier, `Ctrl+G` inclut les entrées masquées et `Ctrl+R` ignore la casse. `Entrée` ou un clic sur un résultat ouvre le fichier à la ligne trouvée. `Échap` revient aux résultats.
- Le lecteur propose les numéros de ligne, la coloration et les marqueurs Git. Activez les options au clavier ou à la souris avant d’ouvrir le fichier.
- Depuis le menu, `H` ouvre l’historique des fichiers de la session. `Y` copie depuis les résultats ou un aperçu dans les terminaux compatibles OSC 52.
- `Échap` revient au menu ou annule une lecture/recherche en cours. `Q` quitte le menu et revient en arrière depuis une vue de résultats. Dans une saisie, `q` est une lettre ordinaire.
- Les flèches et `Page préc.` / `Page suiv.` font défiler les résultats. `←` / `→` permettent de lire les lignes longues. La molette fait défiler verticalement.
- Une opération sur les paquets présente son plan et les options disponibles. Le mode Simulation affiche le plan sans lancer de gestionnaire. **`O` ou le bouton « Exécuter » lance l’opération** ; `Entrée` seul ne la confirme pas. Les invites du gestionnaire s’affichent dans le terminal normal. Appuyer ensuite sur `Entrée` pour revenir au Cockpit. En cas d’échec, le Cockpit affiche les 20 dernières lignes de la sortie d’erreur.
- Dans le moniteur, `Espace` met les mesures en pause ou les reprend. Les flèches horizontales révèlent les mesures des lignes longues ; les flèches verticales parcourent les volumes et interfaces. `Ctrl+C` quitte l’application en restaurant les réglages du terminal.

Le Cockpit nécessite au moins 52 colonnes et 18 lignes. Les aperçus de fichiers et de résultats sont limités à 512 Kio ; utiliser la CLI pour une sortie complète. La recherche et les lectures s’exécutent en arrière-plan pour conserver la navigation et l’annulation.

## Fichiers et sorties

Dans une redirection, `sf l` produit uniquement les noms et `sf c` conserve les octets d’origine. Les options `--long`, `--number` et `--color` permettent de demander une présentation explicite. `NO_COLOR` non vide désactive les couleurs, même avec `--color always`.

La coloration utilise Syntect et les syntaxes intégrées. `COLORTERM=truecolor` ou `24bit` active les couleurs 24 bits ; sinon une palette de terminal à 256 couleurs est utilisée. Les caractères de contrôle sont échappés dans les aperçus enrichis. `--plain` reste une copie brute.

Dans `sf l --long`, les deux colonnes Git correspondent à l’index et à l’arbre de travail : `M` modifié, `A` ajouté, `D` supprimé, `R` renommé, `??` non suivi. Les dossiers résument leurs descendants ; `*` indique plusieurs états différents dans une même colonne. Un fichier supprimé n’apparaît plus dans la liste du disque, mais son dossier peut porter un état `D`. Hors dépôt Git, les colonnes restent vides.

`sf l -t` parcourt les sous-dossiers sans suivre les liens symboliques. Ajoutez `-a` pour voir les entrées masquées et `-l` pour afficher les détails même dans une redirection. La vue détaillée affiche une icône par type de fichier, les permissions Unix au format `rwxr-xr-x` ou l’indication lecture/écriture sous Windows, la taille et le statut Git.

Dans le terminal et dans le Cockpit, le lecteur signale les différences d’un fichier suivi avec le dernier commit Git. La marge utilise `+` pour un ajout, `~` pour une modification et `-` à côté d’une ligne voisine pour une suppression. Utilisez `sf c --git fichier` pour afficher ces marqueurs et les numéros de ligne dans une redirection.

La recherche respecte les exclusions `.gitignore` et ignore le dossier `.git`. Les liens symboliques ne sont pas suivis pour lire du contenu. Les fichiers identifiés comme binaires ne sont pas recherchés.

Dans le Cockpit, ouvre **Paramètres → Langue** pour choisir au clavier ou à la souris. En ligne de commande, utilise par exemple `sf lang es`. Langues disponibles : français (`fr`), anglais (`en`), espagnol (`es`), allemand (`de`), italien (`it`), arabe (`ar`), russe (`ru`), portugais (`pt`), chinois simplifié (`zh`) et japonais (`ja`). Les menus et l’aide CLI sont traduits. Les textes secondaires sans traduction utilisent l’anglais. Certains diagnostics internes restent en français et la présentation de l’arabe dépend de la prise en charge du texte de droite à gauche par le terminal.

Le menu et l’aide s’affichent en français par défaut. Utilisez `sf lang fr` pour revenir au français, ou `sf langue fr` en mode FR strict. Les autres langues ajoutent automatiquement leurs noms de commandes. Les raccourcis courts restent disponibles.

| Langue | Lire un fichier | Afficher l’aide du lecteur |
| --- | --- | --- |
| Français, avec `sf fr on` | `sf lire` | `sf aide lire` |
| Anglais | `sf read` | `sf help read` |
| Espagnol | `sf leer` | `sf ayuda leer` |
| Allemand | `sf lesen` | `sf hilfe lesen` |
| Italien | `sf leggi` | `sf aiuto leggi` |
| Arabe | `sf قراءة` | `sf مساعدة قراءة` |
| Russe | `sf читать` | `sf справка читать` |
| Portugais | `sf ler` | `sf ajuda ler` |
| Chinois simplifié | `sf 读取` | `sf 帮助 读取` |
| Japonais | `sf 読む` | `sf ヘルプ 読む` |

Le mode `sf fr on` ajoute aussi les noms français à ceux de la langue choisie. Le mode `sf fr strict` impose les noms français pour ses commandes principales. Les noms de commandes intégrés et leurs traductions ont priorité sur les alias personnels.

### Commandes françaises et assistant

`sf fr on` active les formes courtes et françaises et les affiche dans `sf aide`. `sf fr strict` demande les formes françaises, comme `sf maj` pour la mise à jour ou `sf lire` pour le lecteur. Utilisez `sf aide` pour l’aide générale et `sf aide lire` ou `sf lire --aide` pour celle du lecteur (avec le mode FR activé). `--help` reste également accepté. `sf fr off` reprend le mode standard. L’ancien nom `sf vf` reste accepté. Dans une session Bash ou zsh interactive, `eval "$(sf fr shell)"` active les raccourcis shell et les traductions pour Nala, Homebrew et Git. Sous PowerShell, utilisez `Invoke-Expression (sf fr shell --shell powershell | Out-String)` dans une session interactive.

L’assistant accessible par `sf ask` ou `?` dans le Cockpit utilise un catalogue local. Aucune installation ni configuration supplémentaire n’est requise. Pour les opérations sur les paquets, il propose la simulation. Une demande hors catalogue reçoit une réponse sans commande générée. Les aperçus sur fichiers examinent les fichiers ordinaires visibles du dossier indiqué.

```sh
sf ask "renommer les fichiers" --directory . --prefix Photo --select '\.jpg$'
sf ask "supprimer les fichiers" --directory . --select '\.tmp$'
```

## Configuration

Le premier lancement normal crée `~/.config/sayf/config.toml` (sur Windows : `%USERPROFILE%\.config\sayf\config.toml`). Un `XDG_CONFIG_HOME` absolu remplace ce répertoire de base. Un [modèle commenté](config.example.toml) montre les options disponibles. `sf theme` affiche la valeur active sans créer de fichier. Pour changer le thème, utilisez `sf theme parchment` ou `sf theme obsidian`. Les autres réglages et les commentaires sont conservés. Le Cockpit applique le thème au prochain lancement.

La section `[aliases]` permet de créer des raccourcis vers les commandes intégrées. Avec `ll = ["l", "-l"]`, `sf ll Documents` équivaut à `sf l -l Documents`. Chaque argument occupe une entrée du tableau, y compris les chemins contenant des espaces. Les commandes intégrées restent prioritaires. Sayf ajoute les arguments saisis après ceux du tableau et applique les validations de la commande d’origine.

```toml
theme = "obsidian" # ou "parchment" pour Papier

[modules]
pkg = true
files = true
search = true
sys = true

[packages]
# NixOS uniquement : chemin absolu du flake à mettre à jour et reconstruire
# nix_flake = "/etc/nixos"
```

Les modules désactivés sont refusés par la CLI et indiqués dans le Cockpit. Le moniteur écrit automatiquement un relevé unique quand il est redirigé. Les débits réseau sont des moyennes entre deux mesures ; les volumes affichent l’espace occupé et la capacité.

## Gestionnaires

| Plateforme | Installation / suppression | Mise à jour |
| --- | --- | --- |
| Debian / Ubuntu | Nala | Nala, puis Flatpak si disponible |
| Fedora | DNF5 | DNF5 |
| Arch et dérivées | Paru, sinon Pacman | Paru, sinon Pacman |
| macOS | Homebrew | Homebrew et Mac App Store via `mas` si disponible |
| NixOS | Profil utilisateur Nix | Profil, ou flake configuré et reconstruction NixOS |
| Windows | WinGet, un identifiant exact par paquet | WinGet, puis Scoop si disponible |

Sur NixOS, utiliser des références comme `nixpkgs#ripgrep` pour l’installation et les noms du profil pour la suppression. Les commandes `i` et `rm` agissent sur le profil utilisateur, même lorsqu’un flake est configuré pour `u`. Sur Windows, utiliser les identifiants WinGet complets, par exemple `BurntSushi.ripgrep.MSVC`. Les mises à jour Homebrew, WinGet et Scoop concernent les paquets applicatifs, pas une mise à niveau complète de l’OS.

## Vérification

```sh
cargo fmt --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --locked --release --bins
python3 scripts/terminal_smoke.py target/release/sf # macOS / Linux
```

Les tests contrôlent les plans de chaque plateforme, les arguments et les erreurs des gestionnaires, l’absence d’effets en simulation, Git, la coloration, le moniteur et les interactions du Cockpit. Les tests d’exécution des paquets utilisent des gestionnaires factices isolés ; ils ne modifient pas les paquets de la machine.

La CI exécute la compilation et les tests sur Linux, macOS et Windows. Sa configuration est fournie dans `.github/workflows/ci.yml` ; son exécution nécessite un dépôt GitHub. Les validations locales effectuées pour cette version sont consignées dans le [bilan des validations](docs/VALIDATION.md).

La recette Nix se lance depuis la racine avec `nix run path:.`. Le workflow `.github/workflows/release.yml` prépare un brouillon de release GitHub à partir d’un tag correspondant à la version de `Cargo.toml`, avec les archives Linux, Windows et macOS (Intel et Apple Silicon), les sources, les empreintes SHA-256 et la formule Homebrew générée à partir des deux archives macOS.

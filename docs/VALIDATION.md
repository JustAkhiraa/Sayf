# Validation de Sayf 0.1.0

Vérifications effectuées le 5 décembre 2026 dans ce dossier.

## Environnement

- macOS 27.2.1, architecture arm64.
- Rust 1.100.1 et Cargo 1.100.1.
- Dépendances verrouillées dans `Cargo.lock`, compilation hors ligne après leur téléchargement.
- Les deux exécutables utilisent la même bibliothèque applicative.

## Contrôles réussis

| Contrôle | Résultat |
| --- | --- |
| `cargo fmt --check` | Réussi |
| `cargo check --offline --locked --all-targets` | Réussi, sans avertissement |
| `cargo clippy --offline --locked --all-targets -- -D warnings` | Réussi |
| `cargo test --offline --locked --all-targets` | 19 tests réussis : 11 unitaires et 8 d’intégration |
| `cargo check --offline --locked --target x86_64-pc-windows-gnu --all-targets` | Réussi ; vérification de compilation uniquement |
| `cargo build --offline --locked --release --bins` | `sf` et `sayf` produits, sans avertissement |
| `python3 scripts/terminal_smoke.py target/release/sf` | Réussi dans un pseudo-terminal réel |
| `sf i ripgrep fd --dry-run` | Code 0 ; plan Homebrew `install -- ripgrep fd` |
| `sf rm ripgrep fd --dry-run` | Code 0 ; plan Homebrew `uninstall -- ripgrep fd` |
| Configuration pendant les simulations | Aucun fichier créé |
| `sf s --once` | CPU, mémoire, disques et réseau présents, sortie sans séquences ANSI |
| `sf c --plain src/lib.rs` | Sortie identique aux octets du fichier |
| `sf --version` et `sayf --version` | `sayf 0.1.0` |

Les commandes Cargo de contrôle, compilation et tests ont été exécutées avec `RUSTFLAGS=-D warnings`.

## Couverture des tests

Les tests unitaires couvrent les plans d’installation, suppression et mise à jour des familles Debian, Fedora, Arch, NixOS, macOS et Windows, les gestionnaires absents, le flake Nix absolu, l’absence d’APT, le parsing des états Git et les états de l’interface.

Les tests d’intégration vérifient les deux noms de la CLI, la simulation sans effets, les arguments transmis aux gestionnaires, la propagation des erreurs, le rejet des noms de paquets invalides, les fichiers et la recherche, Git, la coloration, `NO_COLOR`, les octets bruts et le moniteur.

Le parcours en pseudo-terminal pilote la lecture d’un fichier, la liste ouverte à la souris, la recherche, la confirmation et l’exécution d’un gestionnaire factice, l’annulation d’une suppression, le moniteur, sa pause et sa reprise, le retour au menu et les sorties `Q` et `Ctrl+C`. Les réglages du terminal sont comparés avant et après.

## Interface et documentation

Les captures des cellules Ratatui ont été contrôlées dans les thèmes Obsidian et Papier à 100 × 26, 60 × 20, 52 × 18 et dans l’état trop petit à 30 × 16. Les données système de ces captures sont des fixtures de test ; le programme utilise les mesures réelles de `sysinfo`.

La revue a demandé deux corrections : accès aux mesures sur les lignes longues et zones de clic du pied de page. Les deux sont résolues, avec le verdict **ship limité à ces deux points**. Les flèches horizontales font défiler les lignes ; les indications de la seconde ligne du pied de page sont inertes à la souris. Des tests ciblés couvrent les deux comportements.

`SUIVI.html` et `GUIDE.html` ont été ouverts dans le navigateur. Les liens locaux, les ancres et les titres principaux ont aussi été contrôlés. Le suivi est généré depuis `work/project-status.json` et actualisé à chaque étape ; le guide reprend le README et une explication de l’architecture.

## Validations non réalisées ici

- **Linux natif :** aucun test n’a été exécuté sur Linux. Docker est installé, mais l’accès à son socket est refusé dans cette session.
- **Windows natif :** la vérification de compilation croisée ne constitue pas un test d’exécution sur Windows.
- **Gestionnaires réels :** aucun paquet réel n’a été installé ou supprimé. Les plans ont été vérifiés et les chemins d’exécution testés avec des gestionnaires factices isolés. L’intégration réelle doit être vérifiée sur des environnements de test adaptés.
- **CI distante :** le workflow Linux/macOS/Windows est fourni, mais n’a pas été déclenché depuis cette session. Ce dossier n’est pas actuellement un dépôt Git.

Ces points restent explicitement visibles dans le suivi. Aucune compatibilité native non testée n’est présentée comme validée.

## Livrables

Les archives dans `dist/` contiennent les sources et la documentation ; l’archive macOS arm64 contient également `sf` et `sayf`. Le script `scripts/package.py` vérifie l’intégrité ZIP et produit `dist/SHA256SUMS`. Le binaire extrait de l’archive macOS a été lancé pour contrôler sa version.

## Reprise du 6 décembre 2026

La copie issue de la réorganisation passe les 19 tests Rust et le parcours en pseudo-terminal sur macOS avant modification. Après l’ajout de `sf theme`, le formatage, Clippy, la compilation des deux binaires de développement, les 20 tests Rust et le parcours en pseudo-terminal passent hors ligne. Les simulations `sf i ripgrep fd --dry-run` et `sf rm ripgrep fd --dry-run` affichent les plans Homebrew attendus. Elles laissent le dossier de configuration temporaire vide.

Le test de thème couvre la consultation sans création, l’écriture initiale, la conservation des options et commentaires, le refus d’une configuration invalide et la préservation des liens symboliques sur Unix. Le modèle TOML ainsi que les liens locaux et les ancres des deux fichiers HTML ont été vérifiés.

## Validation de l’incrément Cockpit et distribution

Le contrôle local d’Antigravity confirme la cohérence du workflow CI et des chemins sur macOS. Le point signalé concernant le chemin préfixé par Windows a été traité en transmettant le dossier d’origine à `git -C`. Les chemins comparés par Sayf restent normalisés.

Le formatage, Clippy, les 22 tests Rust et les parcours en pseudo-terminal sur les binaires debug et release passent sur macOS. Le test interactif ouvre notamment un fichier depuis la liste de l’explorateur. La vérification croisée avec la cible `x86_64-pc-windows-gnu` passe. Les deux workflows sont syntaxiquement lisibles. Il reste à exécuter la CI distante, les tests natifs Linux et Windows, les opérations sur des gestionnaires réels et la recette Nix.

## Validation de la recherche, des réglages et des aperçus

Les 23 tests Rust, dont huit instantanés de rendu Ratatui, passent sur macOS. Le parcours en pseudo-terminal valide la coloration du lecteur, la lecture à la ligne trouvée depuis la recherche, le retour aux résultats, ainsi que l’enregistrement du mode VF, de la langue et de l’état d’un module. Les tests CLI vérifient que l’aperçu de renommage et de suppression laisse les fichiers intacts. Clippy passe et la cible Windows GNU compile depuis macOS.

`sf doctor --updates` a interrogé le vrai Homebrew en lecture seule. La formule Homebrew est générée à partir des empreintes des archives macOS pour Apple Silicon et Intel. Sa syntaxe Ruby a été validée sur des archives de test. L’exécution de la release distante, de Nix et des scripts PowerShell natifs reste à vérifier dans les environnements correspondants.

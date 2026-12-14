# Validation de Sayf

## Sayf 0.5.1 · 14 décembre 2026

Sur macOS Apple Silicon, les 63 tests Rust et les parcours du terminal avec et sans couleurs ont réussi. Les tests couvrent le retour au menu complet, le clic sur Apparence et lecture, les deux choix de réinitialisation et l’annulation. Le scénario de réinitialisation vérifie les favoris, les alias, les réglages locaux et la conservation des fichiers invalides. Ces essais utilisent des configurations temporaires.

## Sayf 0.5.0 · 13 décembre 2026

La [version 0.5.0](https://github.com/JustAkhiraa/Sayf/releases/tag/v0.5.0) reprend le code du [commit testé](https://github.com/JustAkhiraa/Sayf/commit/92f4b09b4e785ba4ad01b1970d65ab05c51a9483). La préparation de la version stable actualise le numéro de version et la documentation.

### Résultats

| Environnement | Vérification | Résultat |
| --- | --- | --- |
| macOS Apple Silicon | `cargo fmt --check`, Clippy avec avertissements interdits, `cargo test --locked --offline --all-targets` | 41 tests unitaires et 18 tests d’intégration réussis |
| Mac, versions de développement et optimisée | `scripts/terminal_smoke.py` en couleurs et avec `NO_COLOR=1` | Cockpit, éditeur, catalogue, souris, lecture guidée, tableau de bord, restauration du terminal et mise à jour isolée réussis |
| Bash et Zsh | Charger `sf z --init`, enregistrer un chemin contenant espaces, crochets et caractères spéciaux, puis utiliser `sz` | Retour dans le dossier vérifié |
| Ubuntu 24.04 | Installer et retirer `hello`, télécharger `hello` et `sl` et réutiliser les deux archives | Simulations et état final contrôlés avec dpkg |
| Ubuntu 24.04 en boucle locale | Couper la première réponse HTTP à 4 096 octets sur 32 768 | Au deuxième lancement, seule la fin est demandée. Le troisième lancement réutilise le fichier validé sans requête HTTP |
| macOS 15 et Windows Server 2025 | Installation, vérification, simulation du retrait et retrait de `hello` via Homebrew ou de `sharkdp.hyperfine` via WinGet | Présence puis absence vérifiées avec le gestionnaire |
| Machine virtuelle NixOS x86-64 | Installer `hello` puis `tree` dans un profil de test. Vérifier `sf undo` et `sf undo --apply` | L’aperçu conserve les deux commandes. Après retour, `hello` reste disponible et `tree` disparaît |

[Essais isolés des gestionnaires et de NixOS](https://github.com/JustAkhiraa/Sayf/actions/runs/49123826508) · [Intégration continue de la branche](https://github.com/JustAkhiraa/Sayf/actions/runs/49123826452)

Le test du terminal ouvre le panneau d’apparence en dix langues. Il vérifie le passage à la lecture guidée, le retour au tableau de bord et la persistance du réglage. Ce test automatique ne remplace pas une évaluation par des lecteurs.

Le script `scripts/real_managers.py` réserve les modifications de paquets aux machines temporaires hébergées par GitHub. Les essais locaux emploient des gestionnaires factices et une installation de Sayf isolée. Les vérifications de mise à jour couvrent la simulation, la désactivation, une empreinte erronée et le passage à une version de test.

### Mesure sur Ubuntu

Sur [cette exécution](https://github.com/JustAkhiraa/Sayf/actions/runs/49093476550), chaque outil a installé trois fois le petit paquet `hello` sur le même hôte Ubuntu, avec un cache préchargé et un ordre tournant. Les retraits et contrôles de présence sont exclus du chronométrage.

| Commande d’installation | Médiane |
| --- | ---: |
| APT | 1,887 s |
| Sayf avec APT | 1,957 s |
| Nala | 2,325 s |

Sur ce cas, Sayf prend 70 ms de plus qu’APT. Un seul paquet et trois essais par outil ne permettent pas de conclure sur les grosses mises à jour ou la vitesse d’un miroir. `sf fetch --fast` a fait l’objet d’un test fonctionnel séparé, sans mesure de vitesse.

### Catalogue et limites

Le catalogue contient 858 identifiants Sayf distincts dans 20 catégories. Le contrôle par `scripts/verify_catalog.py` a retrouvé les références renseignées dans les index consultés, soit 446 pour WinGet, 829 pour Homebrew, 283 pour Flathub et 266 pour Debian. Une fiche peut concerner plusieurs plateformes. Le script attend, dans cet ordre, la base SQLite WinGet, les deux listes JSON Homebrew de casks et de formules, la liste JSON des identifiants Flathub et le fichier `Packages.xz` de Debian.

Cette vérification porte sur les identifiants. Elle ne garantit ni l’installation de chaque fiche, ni l’équivalence de tous les paquets entre plateformes. La disponibilité dépend de la machine et des dépôts. Les retraits groupés utilisent une sélection distincte de celle d’installation. Un test de non-régression vérifie que la sélection initiale est retrouvée en revenant au catalogue.

Restent à vérifier sur des postes utilisateurs les invites graphiques de Windows 11, les mises à jour de grands parcs, les cas de blocage propres à chaque dépôt et le confort de lecture avec des personnes dyslexiques ou ayant un TDAH. Certains diagnostics et panneaux restent en français ou en anglais. Le retour arrière automatique est limité au profil utilisateur Nix.

---

## Archives des validations de Sayf 0.1.0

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

# AGENT.md — Directives de Développement pour Sayf (`sf`)

Ce fichier définit les règles d'architecture, de design, d'ergonomie et de qualité logicielle pour **Sayf** (raccourci binaire : `sf`). Tout agent de développement IA intervenant sur ce dépôt doit lire et respecter ces instructions avant de modifier ou créer du code.

---

## 1. Vision & Philosophie du Projet

**Sayf** (سيف — *l'épée*) est un **multicall binary** moderne écrit en Rust, inspiré de BusyBox, mais conçu pour le poste de travail moderne. Il fusionne en un seul exécutable rapide, portable et esthétique les utilitaires essentiels du quotidien (gestionnaire de paquets unifié, explorateur de fichiers, lecteur de code coloré, recherche ultra-rapide et moniteur système).

### Les 4 Piliers Non-Négociables
1. **Ergonomie radicale :** Aucune commande à rallonge. Tout doit être accessible en 1 à 2 lettres (`sf u`, `sf l`, `sf f`) ou via le Cockpit visuel (`sf`).
2. **Design "Renaissance du Terminal" :** Fini les murs de texte gris illisibles. Chaque sortie doit avoir la clarté, les proportions et l'élégance d'une interface web moderne.
3. **Abstraction Multi-OS transparente :** L'utilisateur tape la même commande sur Linux (Debian, NixOS, Fedora, Arch), macOS et Windows ; Sayf adapte son moteur interne en silence.
4. **Modularité stricte :** Chaque fonctionnalité est isolée dans son propre module Rust et activable/désactivable via `config.toml`.

---

## 2. Architecture des Fichiers

```text
sayf/
├── AGENT.md                # Ce fichier (règles d'architecture et conventions)
├── Cargo.toml              # Configuration Cargo (binaires `sayf` et `sf`)
├── config.example.toml     # Modèle de configuration utilisateur
└── src/
    ├── main.rs             # Point d'entrée CLI/TUI & routage `clap`
    ├── config.rs           # Gestion de ~/.config/sayf/config.toml & alias utilisateur
    ├── os.rs               # Détection OS, distribution Linux & moteurs de paquets
    ├── ui/
    │   ├── mod.rs          # Moteur TUI plein écran (Ratatui + Crossterm)
    │   ├── theme.rs        # Palettes TrueColor (Obsidian Forge & Parchment)
    │   └── widgets.rs      # Composants UI réutilisables (cartes, jauges, timelines)
    └── modules/
        ├── mod.rs          # Registre des modules activés
        ├── pkg.rs          # `sf u` (update), `sf i` (install), `sf rm` (remove)
        ├── files.rs        # `sf l` (liste enrichie) & `sf c` (lecteur coloré)
        ├── search.rs       # `sf f` (recherche hybride noms + contenu)
        └── sys.rs          # `sf s` (moniteur système CPU/RAM/Disques/Réseau)
```

---

## 3. Contrats d'Interface & Commandes

### Commandes Natives
* `sf` (aucun argument) : Lance le **Cockpit TUI** interactif (navigation clavier + clics souris + palette de commandes rapide).
* `sf u [--dry-run]` : Met à jour l'ensemble du système et des paquets selon l'OS détecté.
* `sf i <paquet...>` : Installe un ou plusieurs paquets.
* `sf rm <paquet...>` : Désinstalle un ou plusieurs paquets et nettoie les dépendances orphelines.
* `sf l [chemin] [-a] [-t]` : Liste les fichiers avec icônes, tailles formatées, permissions lisibles et statut Git (`-t` pour vue en arbre).
* `sf c <fichier>` : Affiche le contenu d'un fichier avec coloration syntaxique (`syntect`), numéros de lignes et marqueurs Git.
* `sf f <motif> [chemin]` : Recherche simultanément dans les **noms de fichiers** et dans le **contenu texte** (en ignorant automatiquement `.git`, `node_modules`, `target` via la crate `ignore`).
* `sf s` : Affiche le tableau de bord matériel (jauges CPU, RAM, disques montés et débit réseau).
* `sf theme [obsidian|parchment]` : Bascule le thème visuel dans la configuration.

### Commandes Dynamiques (Extensibilité)
* Le fichier `~/.config/sayf/config.toml` permet à l'utilisateur de définir une section `[aliases]`.
* Si l'utilisateur tape `sf <nom_alias>`, `main.rs` vérifie si `<nom_alias>` existe dans `config.aliases` avant de renvoyer une erreur de commande inconnue, et exécute la commande associée dans le wrapper visuel de Sayf.

---

## 4. Règles d'Abstraction Multi-OS (`src/os.rs`)

Au démarrage, `os.rs` identifie l'environnement cible et expose une interface unifiée `SystemEnvironment`.

* **Linux — Debian / Ubuntu / dérivés (`ID=debian` ou `ID_LIKE=debian` dans `/etc/os-release`) :**
  * **RÈGLE CRITIQUE :** Utiliser **exclusivement `nala`** (`sudo nala update && sudo nala upgrade -y`, `sudo nala install`, `sudo nala remove --autoremove`).
  * **Ne jamais appeler ni suggérer `apt` ou `apt-get`**, sauf si le binaire `nala` est absent du système (auquel cas afficher une invite claire pour installer `nala` en premier lieu).
  * Si `flatpak` est installé sur la machine, chaîner automatiquement `flatpak update -y` lors de `sf u`.
* **Linux — NixOS (`ID=nixos`) :**
  * Détecter la présence d'un flake système (`/etc/nixos/flake.nix`) ou d'une configuration classique, et orchestrer la mise à jour avec un résumé clair des paquets modifiés.
* **Linux — Arch / Fedora :**
  * Utiliser `paru` (ou `yay` / `pacman`) sur Arch, et `dnf5` (ou `dnf`) sur Fedora.
* **macOS (`target_os = "macos"`) :**
  * Piloter `brew` (`brew update && brew upgrade && brew cleanup`) en filtrant le bruit inutile de la sortie standard pour n'afficher que les barres de progression et les paquets mis à jour.
  * Chaîner `mas upgrade` si `mas` (Mac App Store CLI) est installé.
* **Windows (`target_os = "windows"`) :**
  * Piloter `winget` avec les drapeaux silencieux (`--accept-package-agreements --accept-source-agreements --silent`) pour éviter toute fenêtre pop-up bloquante.
  * Chaîner `scoop update *` si Scoop est détecté.

---

## 5. Standards Visuels & Design (`src/ui/`)

1. **Proportions & Géométrie :**
   * Utiliser systématiquement des bordures arrondies Unicode (`╭`, `─`, `╮`, `│`, `╰`, `╯`).
   * Conserver des marges internes (padding) d'au moins 1 caractère horizontalement pour que le texte ne touche jamais les bordures.
2. **Iconographie Cohérente :**
   * Succès : `✓` | En cours / Action rapide : `⚡` | Étape suivante : `➜` | Erreur : `✗` | Attention : `⚠`
3. **Gestion des Thèmes (`src/ui/theme.rs`) :**
   * Support **TrueColor (24-bit)** obligatoire.
   * **Thème par défaut (`obsidian`) :** Fond sombre `#0F111A`, panneaux `#181B28`, texte `#E2E8F0`, accent principal ambre/or `#F59E0B`, accent secondaire cyan `#38BDF8`.
   * **Thème clair reposant (`parchment`) :** Fond papier chaud `#FDF5E6`, panneaux `#F5EBD6`, texte encre `#1E293B`, accent principal bordeaux `#9F1239`, accent secondaire bleu cobalt `#1D4ED8`.
4. **Sobriété des Logs :**
   * Ne jamais inonder le terminal avec la sortie brute des sous-processus (`nala`, `brew`, `winget`) sauf si le drapeau `--verbose` (`-v`) est passé ou si le code de retour est non nul (en cas d'erreur, afficher les 20 dernières lignes de `stderr` encadrées en rouge).

---

## 6. Conventions de Code Rust & Workflow de Développement

* **Gestion d'erreurs :** Utiliser `anyhow::Result` dans l'application et `thiserror` pour les erreurs typées dans `os.rs` et `config.rs`.
* **Zéro Panique :** L'usage de `.unwrap()` et `.expect()` est strictement interdit en dehors des tests unitaires (`#[cfg(test)]`).
* **Asynchrone & Performance :** Privilégier la parallélisation légère (`rayon` ou `std::thread`) pour le parcours de fichiers (`sf f`, `sf l`) plutôt qu'un runtime async lourd si non nécessaire.
* **Compilation Double Binaire :** Dans `Cargo.toml`, définir deux cibles `[[bin]]` pointant toutes deux vers `src/main.rs` : `name = "sayf"` et `name = "sf"`.
* **Validation avant livraison :** Toute modification doit compiler sans aucun avertissement (`cargo clippy -- -D warnings` et `cargo test`).

---

## 7. Psychologie Produit : Emotional Design & Modèle Hooked

### Emotional Design (Don Norman — *Emotional Design*)
Chaque écran, commande et message d’erreur doit satisfaire les 3 niveaux de perception :
1. **Niveau Viscéral (l’apparence immédiate) :**
   * Soigner le premier coup d’œil : palettes équilibrées (`obsidian` / `parchment`), bordures arrondies `╭─╮`, respiration interne (padding ≥ 1), hiérarchie claire des titres et accents sans surcharge.
   * Garantir une lisibilité irréprochable même sur terminal 256 couleurs ou sous `NO_COLOR`.
2. **Niveau Comportemental (l’efficacité et le sentiment de maîtrise) :**
   * Latence perçue quasi nulle : ouvrir le Cockpit instantanément, exécuter les lectures/recherches dans un thread annulable (`Échap`), offrir un `--dry-run` rapide et fiable.
   * Feedback immédiat et rassurant (`✓`, `⚡`, `➜`, `✗`, `⚠`), raccourcis cohérents (`1`–`7`, souris + clavier) et restauration garantie du terminal en cas d’erreur.
3. **Niveau Réflexif (l’identité et la confiance durable) :**
   * Honorer la promesse du nom (*Sayf*, l’épée : net, précis, sans lourdeur) : montrer exactement le plan avant toute modification système, préserver les pipes bruts, ne jamais surprendre ni cacher ce qui va être exécuté.

### Modèle *Hooked* (Nir Eyal — *Hooked*) appliqué de façon éthique
Transformer `sf` en réflexe quotidien utile — sans manipulation, bruit ni notifications intrusives :
1. **Déclencheur (*Trigger*) :**
   * *Externe discret* : commande unique de 2 lettres (`sf`), aide contextuelle directe, et suggestion claire de l’étape suivante après un blocage (ex. installer `nala` si absent).
   * *Interne* : associer `sf` aux moments clés du poste de travail (« je veux vérifier mon système / trouver un fichier / mettre à jour ma machine » → `sf s`, `sf f`, `sf u`).
2. **Action (Friction minimale — modèle Fogg `B = MAP`) :**
   * Aucun drapeau verbeux obligatoire pour les usages courants ; saisie tolérante aux espaces dans le Cockpit ; valeurs par défaut intelligentes (auto-détection OS, TTY vs pipe).
3. **Récompense Variable (*Variable Reward* — Chasse & Maîtrise) :**
   * *Chasse* : découvertes rapides et lisibles (statut Git synthétisé par dossier dans `sf l`, extraits colorés dans `sf c`, résultats ciblés dans `sf f`).
   * *Maîtrise* : vue claire de l’état machine (`sf s`), plan net avant exécution (`sf u --dry-run`), sentiment d’un poste de travail propre et sous contrôle.
4. **Investissement (*Investment*) :**
   * Plus l’utilisateur adapte `~/.config/sayf/config.toml` (`theme`, `[modules]`, futurs `[aliases]`, `nix_flake`), plus l’outil reflète son environnement et renforce sa valeur au lancement suivant.

---

## 8. Organisation du Projet & Méthodes de Productivité

Appliquer ces principes éprouvés à la gestion des fichiers et du travail :
* **PARA (*Building a Second Brain* — Tiago Forte) :** Séparer strictement **Actif** (racine Cargo, `src/`, `tests/`), **Ressources** (`docs/` pour guides, bilans, références) et **Archives** (ne jamais laisser de dossiers datés ou d’anciens `.zip` de brouillon dans le dépôt actif — voir `RANGEMENT.md`).
* **GTD (*Getting Things Done* — David Allen) :** Maintenir une source de vérité unique des engagements dans `work/project-status.json` → `SUIVI.html`, en séparant clairement *En cours*, *À faire*, *Terminé* et *Validations hors session*.
* **Atomic Habits (James Clear) :** Rendre la qualité automatique via de petites boucles systématiques après chaque étape (`cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `python3 scripts/update_docs.py`).

---

## 9. Structure du Code, Design Patterns & Règles sur les Singletons

### Architecture & Clean Code (*Clean Architecture* / *A Philosophy of Software Design*)
* **Frontières strictes :** La couche métier (`src/modules/`, `src/os.rs`, `src/config.rs`) ne doit jamais dépendre de `src/ui/` (Ratatui/Crossterm).
* **Refus des fichiers « Dieu » :** Découper chaque module par responsabilité unique (~300–400 lignes max par fichier cible). Dans `src/ui/`, séparer la machine à états (`state.rs`), le rendu (`render.rs`), les composants réutilisables (`widgets.rs`) et les palettes (`theme.rs`).

### Design Patterns privilégiés en Rust
* **Command / Plan (`UpdatePlan`, `Step`) :** Toujours construire un plan de données inspectable avant d’exécuter des effets de bord système (rend `--dry-run`, la confirmation Cockpit et les tests unitaires triviaux).
* **Strategy / Adapter par plateforme :** Centraliser la détection (`Platform`, `Host`) et le choix de moteur dans `src/os.rs` et `src/modules/pkg.rs`, sans disperser de `#[cfg(target_os)]` dans la logique UI ou CLI.
* **State Machine pure (Cockpit) :** Modéliser l’écran TUI par un `enum View` et des transitions pures testables sur buffers Ratatui sans vrai terminal.
* **RAII Guard (`Drop`) :** Encapsuler toute ressource critique (mode brut/souris du terminal, fichiers temporaires atomiques) dans un type implémentant `Drop`.

### Règle stricte sur les Singletons
* **Interdit pour tout état applicatif ou métier :** Aucun `static mut`, ni `OnceLock<Mutex<...>>` / `LazyLock<Mutex<...>>` pour `Config`, `Host`, `Monitor`, les alias ou l’état du Cockpit. Toujours passer ces contextes par **injection de dépendances** (paramètres explicites) pour garantir l’isolation des tests, l’absence d’effets en `--dry-run` et la sûreté concurrentielle.
* **Autorisé uniquement pour les caches immuables en lecture seule :** Utiliser `std::sync::LazyLock` (sans mutabilité) uniquement pour des données statiques coûteuses à initialiser (ex. `SyntaxSet` et `ThemeSet` de `syntect` dans `src/modules/files.rs`), afin d’éviter de les recharger à chaque lecture de fichier.
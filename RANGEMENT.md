# Rangement optimal du projet Sayf (depuis la racine)

Ce document décrit pourquoi l’arborescence actuelle autour de `Sayf/` est désorganisée et comment la restructurer proprement en combinant **PARA** (*Building a Second Brain* — Tiago Forte), **GTD** (*Getting Things Done* — David Allen), **Clean Architecture** (Robert C. Martin) et les conventions standard d’un dépôt **Rust / Cargo + Git**.

---

## 1. Diagnostic de l’état actuel

Depuis `/Users/aaa/Documents/🗃️CLAUDE/Sayf/` :

1. **Racine fictive et imbrication de session :** le vrai projet Cargo (`Cargo.toml`, `src/`, `tests/`) est enfoui deux niveaux plus bas dans `2026-12-05/new-chat/`, ce qui casse l’usage standard de `cargo`, `git` et des IDE dès qu’on ouvre `Sayf/`.
2. **Fichier de directives dupliqué :** `AGENT.md` existe à la fois à la racine (`Sayf/AGENT.md`) et dans `2026-12-05/new-chat/AGENT.md`, avec risque de divergence.
3. **Racine du sous-projet surchargée :** `2026-12-05/new-chat/` mélange au premier niveau :
   - code & manifestes (`Cargo.toml`, `Cargo.lock`, `src/`, `tests/`),
   - 7 fichiers documentaires (`README.md`, `AGENT.md`, `CLAUDE.md`, `REFERENCES.md`, `VALIDATION.md`, `SUIVI.html`, `GUIDE.html`),
   - artefacts générés (`target/`, `outputs/` avec 3 anciens ZIP de brouillon `sayf-v0.1.0*.zip` mélangés aux archives `0.1.0`),
   - outils & métadonnées (`scripts/`, `work/`, `.impeccable/`).

---

## 2. Principes d’organisation retenus

* **PARA (Projects / Areas / Resources / Archives) :**
  * **Actif (Code & Build)** directement à la racine du dépôt (`Cargo.toml`, `src/`, `tests/`).
  * **Ressources & Documentation** regroupées dans `docs/` (`GUIDE.html`, `SUIVI.html`, `VALIDATION.md`, `REFERENCES.md`, captures de revue).
  * **Archives** isolées (ou supprimées une fois validées) pour ne jamais polluer l’espace actif avec les anciennes sessions ou vieux `.zip`.
* **GTD (Trusted System) :**
  * Un seul fichier source de vérité pour l’état des tâches (`work/project-status.json` → génère `docs/SUIVI.html`), distinguant clairement *À faire*, *En cours*, *Terminé* et *Validations externes*.
* **Clean Architecture & Standard Cargo :**
  * La racine ne garde que les points d’entrée universels (manifestes Cargo, `README.md`, `AGENT.md`, `CLAUDE.md`, `config.example.toml`).
  * Le code `src/` est séparé par couches strictes (CLI/Domaine/Plateforme/Interface) sans dépendances inversées.

---

## 3. Arborescence cible optimale

```text
Sayf/                                   # Racine directe du dépôt Git & Cargo
├── .github/
│   └── workflows/ci.yml                # CI multi-OS (Ubuntu, macOS, Windows)
├── .gitignore
├── Cargo.toml                          # Manifeste Cargo (`sayf` et `sf`)
├── Cargo.lock
├── README.md                           # Point d’entrée humain du projet
├── AGENT.md                            # Règles produit, design & architecture (unique)
├── CLAUDE.md                           # Constitution technique & qualité pour les agents IA
├── RANGEMENT.md                        # Ce plan d’organisation (archivable après migration)
├── config.example.toml                 # Modèle de configuration utilisateur
│
├── src/
│   ├── main.rs                         # Point d’entrée `sayf`
│   ├── bin/sf.rs                       # Point d’entrée `sf`
│   ├── lib.rs                          # Routage CLI (`clap`) & orchestration
│   ├── config.rs                       # Chargement/écriture atomique de config.toml
│   ├── os.rs                           # Détection OS & exécutables (Platform, Host)
│   ├── modules/                        # Couche métier (indépendante de Ratatui)
│   │   ├── mod.rs
│   │   ├── pkg.rs                      # Planification & exécution paquets (Command/Plan)
│   │   ├── files.rs                    # Liste enrichie Git & lecteur coloré (`syntect`)
│   │   ├── search.rs                   # Recherche hybride (`ignore` + `regex`)
│   │   └── sys.rs                      # Relevés CPU/RAM/Disques/Réseau (`sysinfo`)
│   └── ui/                             # Couche TUI uniquement (Ratatui + Crossterm)
│       ├── mod.rs                      # Boucle d’événements & Session RAII
│       ├── state.rs                    # Machine à états du Cockpit (testable sans TTY)
│       ├── render.rs                   # Mise en page des écrans
│       ├── widgets.rs                  # Composants réutilisables (jauges, cadres, pied de page)
│       └── theme.rs                    # Palettes TrueColor / 256c / NO_COLOR
│
├── tests/
│   └── cli.rs                          # Tests d’intégration CLI & TUI
│
├── scripts/                            # Outillage de build, test PTY & génération docs
│   ├── update_docs.py
│   ├── package.py
│   └── terminal_smoke.py
│
├── docs/                               # Documentation projet & suivi (HTML + Markdown)
│   ├── SUIVI.html                      # Tableau de suivi généré
│   ├── GUIDE.html                      # Guide complet hors ligne
│   ├── VALIDATION.md                   # Bilan des contrôles réels par OS
│   ├── REFERENCES.md                   # Veille technique (eza, bat, fd, ripgrep, btop, duf)
│   └── review/                         # Captures de revue visuelle (ex-.impeccable/review)
│
├── work/
│   └── project-status.json             # Base JSON unique du suivi GTD
│
├── dist/                               # Livrables propres (archives finales + SHA256SUMS uniquement)
│   ├── sayf-0.1.0-macos-arm64.zip
│   ├── sayf-0.1.0-sources.zip
│   └── SHA256SUMS
│
└── target/                             # Cache de compilation Cargo (ignoré par Git)
```

---

## 4. Plan de migration sûr (sans perte)

1. **Sauvegarder** ou vérifier qu’aucun terminal / éditeur ne pointe sur `2026-12-05/new-chat/`.
2. **Remonter le projet à la racine `Sayf/`** :
   - Déplacer le contenu de `2026-12-05/new-chat/` vers `Sayf/` (en fusionnant `AGENT.md` vers un seul fichier à la racine).
   - Supprimer le dossier vide `2026-12-05/` (et supprimer `work/probe-path` s’il s’agit d’un artefact temporaire).
3. **Regrouper la documentation dans `docs/`** :
   - Déplacer `SUIVI.html`, `GUIDE.html`, `VALIDATION.md`, `REFERENCES.md` et `.impeccable/review/` dans `docs/`.
   - Adapter les chemins de sortie et liens dans `scripts/update_docs.py` et `scripts/package.py` (pour que `SUIVI.html` pointe vers `../src/...` et que `package.py` embarque `docs/`).
4. **Nettoyer les anciens livrables** :
   - Dans `outputs/` (renommé `dist/`), supprimer les archives intermédiaires obsolètes (`sayf-v0.1.0.zip`, `sayf-v0.1.0-ci.zip`, `sayf-v0.1.0-files.zip`) et ne conserver que les archives `0.1.0` vérifiées par `SHA256SUMS`.
5. **Initialiser Git à la racine `Sayf/`** et exécuter la suite complète (`cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `python3 scripts/terminal_smoke.py target/release/sf`).

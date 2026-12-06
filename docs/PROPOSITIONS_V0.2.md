# Propositions d’évolution · Sayf v0.2+

Ce document rassemble les idées produit, graphiques et ergonomiques définies pour la suite de **Sayf (`sf`)**, en s’appuyant sur les principes d’**Emotional Design** (Don Norman), du modèle **Hooked** (Nir Eyal) et de l’architecture Rust définie dans [AGENT.md](../AGENT.md) et [CLAUDE.md](../CLAUDE.md).

---

## 1. Refonte graphique « Renaissance du Terminal »

Objectif : passer d’un affichage texte encadré à une véritable interface terminal riche, expressive et lisible même sur petits terminaux ou sous `NO_COLOR`.

### Améliorations visuelles prévues
* **Jauges, barres et sparklines :**
  * Utiliser `ratatui::widgets::Gauge` et des barres fines Unicode (`█████░░░░░ 54 %`) pour CPU, RAM, Swap et disques dans `sf s`.
  * Ajouter des **sparklines** (`▁▂▃▄▅▆▇█`) sur l’historique récent du CPU et des débits réseau.
  * Présenter les disques et interfaces réseau sous forme de tableaux alignés (au lieu de lignes brutes).
* **Palette enrichie & sémantique :**
  * Ajouter les accents secondaires définis dans [AGENT.md](../AGENT.md) (`#38BDF8` en thème *Obsidian*, `#1D4ED8` en thème *Papier*).
  * Introduire des couleurs sémantiques discrètes (succès vert, alerte ambre, erreur rouge), avec repli propre sur 256 couleurs et respect strict de `NO_COLOR`.
* **En-tête tableau de bord & modales centrées :**
  * Barre supérieure synthétique affichant en un coup d’œil : `OS · Moteur actif · Thème · Langue · Mode VF`.
  * Modales centrées (`Clear` + bordure double/arrondie) pour les confirmations critiques, les sélecteurs rapides et l’encadré rouge des **20 dernières lignes de `stderr`** en cas d’échec d’un gestionnaire de paquets.
* **Micro-animations utiles :**
  * Spinner braille (`⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`) pendant `View::Loading` pour donner un retour comportemental immédiat que le programme travaille et reste annulable (`Échap`).

---

## 2. Choix de la langue (`sf lang` & menu interactif)

Objectif : permettre à l’utilisateur de choisir la langue de toute l’interface (menus, aides, confirmations, erreurs CLI) directement depuis le Cockpit ou en ligne de commande.

### Conception technique
* **Module `src/i18n.rs` sans singleton mutable :**
  * Ajouter `lang: Lang` dans `Config` ([src/config.rs](../src/config.rs)), persisté dans `~/.config/sayf/config.toml` (défaut : `fr`).
  * Utiliser des tables de messages statiques compilées (`&'static str`) indexées par `Lang` (`Fr`, `En`, extensible vers `Ar`, `Es`, `De`).
  * Passer `&Config` (ou `Lang`) par injection de dépendances aux vues et commandes CLI.
* **Commandes & ergonomie :**
  * CLI : `sf lang [fr|en]` (affiche la langue courante ou bascule et sauvegarde atomiquement).
  * Cockpit : sélecteur cliquable dans l’écran **Paramètres** (et raccourci rapide) avec mise à jour immédiate de tous les textes à l’écran.

---

## 3. Commande `sf info` avec l’épée arabe (*Sayf*) dessinée

Objectif : proposer une commande identitaire façon `neofetch` / `fastfetch`, affichant la silhouette d’un *sayf* (épée arabe courbée / *shamshir*) dessinée en caractères à côté de la fiche système et de la configuration de Sayf.

### Maquette de principe

```text
                 ▖            
                 █▄           
                 ███          
                 ████         Sayf (سيف) · v0.2.0
                 ████         ─────────────────────────────────
                 ▄███         OS        macOS · arm64
                 ████         Moteurs   brew, mas
                 ███▀         Langue    Français (fr)
                ████          Thème     Obsidian (TrueColor 24-bit)
               ████           Mode VF   Inactif (standard)
             ▄████            Modules   pkg ✓  files ✓  search ✓  sys ✓
            ▄███▀             Config    ~/.config/sayf/config.toml
          ▄███▀               
        ▄███▀                 ▄▄▄ ▄▄▄ ▄▄▄ ▄▄▄ ▄▄▄ ▄▄▄
  ▄▄  ▄███▀                   
  ▀████████▄                  
     ▄██▀ ▀▀                  
    ▄██▀                      
    ███                       
   ▄███▄                      
   ▀▀▀▀▀                      
```

### Détails d’implémentation
* **Rendu visuel TrueColor :** lame argent/cyan (`#E2E8F0` / `#38BDF8`) avec gravures damassées (`░▒▓`), garde et pommeau or/ambre (`#F59E0B`), poignée sombre/bronze ; version monochrome propre si `NO_COLOR` ou pipe (`sf info | cat`).
* **Responsive :** passage automatique en vue empilée (fiche sous l’épée) si la largeur du terminal est inférieure à 64 colonnes.
* **Double accès :** commande CLI `sf info` et entrée **À propos / Infos** dans le Cockpit.

---

## 4. Mode « Commandes 100 % VF » (`sf vf`)

Objectif : offrir une fonctionnalité originale et ludique permettant de passer toutes les commandes en français — y compris pour les outils système du quotidien (`nala maj`, `sup`, etc.) — sans jamais mettre en péril la stabilité du système.

### Niveau 1 · Commandes natives Sayf en VF
Activable via `sf vf on` / `sf vf off` ou depuis les Paramètres du Cockpit (`vf_mode` dans `config.toml`) :

| Commande standard | Équivalent VF | Rôle |
| --- | --- | --- |
| `sf u` | `sf maj` | Mettre à jour les paquets |
| `sf i` | `sf inst` | Installer des paquets |
| `sf rm` | `sf sup` | Supprimer des paquets |
| `sf l` | `sf liste` | Lister les fichiers |
| `sf c` | `sf lire` | Lire un fichier |
| `sf f` | `sf cherch` | Rechercher noms + contenu |
| `sf s` | `sf sys` | Moniteur système |
| `sf theme` | `sf theme` | Changer de thème |
| `sf lang` | `sf langue` | Changer de langue |
| `sf info` | `sf info` / `sf apropos` | Fiche programme & épée |

* **Gestion des conflits (`strict` vs `mixte`) :**
  * `vf_mode = "strict"` : désactive les sous-commandes anglaises (`u`, `i`, `rm`, `f`…) pour éviter les conflits ou réflexes mixtes, avec un message amical indiquant la commande VF correspondante (*« Mode VF strict actif : utilisez `sf sup` au lieu de `sf rm` »*).
  * `vf_mode = "mixte"` : autorise simultanément les deux jeux de commandes.

### Niveau 2 · Traducteur shell interactif (`sf vf shell`)
Pour obtenir l’effet **`nala maj`** ou **`sup`** directement dans le terminal sans jamais modifier `/bin/rm` ni casser les scripts système :
* Sayf génère un script de fonctions shell à charger dans `.zshrc`, `.bashrc` ou le profil PowerShell via `eval "$(sf vf shell)"`.
* **Exemples de traductions générées :**
  * Commandes Unix de base : `sup` → `rm`, `copie` → `cp`, `deplace` → `mv`, `cree` → `mkdir`, `liste` → `ls`, `trouve` → `find`.
  * Enveloppes intelligentes d’outils :
    * `nala maj` → `nala update && nala upgrade`, `nala inst` → `nala install`, `nala sup` → `nala remove --autoremove`.
    * `brew maj` → `brew update && brew upgrade`, `brew inst` → `brew install`, `brew sup` → `brew uninstall`.
    * `git etat` → `git status`, `git ajout` → `git add`, `git envoi` → `git push`, `git tirage` → `git pull`.
* **Sécurité & réversibilité :** ces fonctions ne s’appliquent qu’au shell interactif de l’utilisateur (jamais aux scripts `#!/bin/sh`), et peuvent être désactivées instantanément avec `sf vf off`.
* En mode `--dry-run`, Sayf peut également afficher la commande VF correspondante à titre pédagogique à côté de la commande réelle exécutée.

---

## 5. Nouveau Cockpit interactif complet (menus & sous-menus d’options)

Objectif : transformer le Cockpit d’un simple lanceur en véritable interface à deux niveaux où chaque entrée propose ses options cliquables avant exécution.

### Parcours prévus
1. **Accueil Cockpit enrichi :**
   * Menu principal numéroté (`1`–`9`) avec icônes à gauche.
   * Panneau de droite dynamique : description + résumé instantané de la machine (OS, moteurs, CPU/RAM rapides).
   * **Palette de commandes rapide** (`Ctrl+P` ou `/`) pour filtrer et ouvrir directement une action, un paramètre ou une bascule thème/langue.
2. **Panneaux d’options contextuels (clavier `Espace`/`Entrée` + souris) :**
   * **1 · Mettre à jour :** cases `[x]` Inclure moteurs secondaires (`mas`/`flatpak`/`scoop`), `[ ]` Simulation (`--dry-run`), `[ ]` Sortie détaillée (`--verbose`), `[ ]` Nettoyage (`brew cleanup` / `autoremove`) + boutons **[Prévisualiser]** et **[Lancer]**.
   * **2 / 3 · Installer & Supprimer :** champ paquets + cases `--dry-run`, `--verbose`, `--autoremove`.
   * **4 · Explorateur de fichiers :** cases `[x]` Cachés (`-a`), `[x]` Détails & Git (`-l`), `[ ]` Vue arbre (`-t`) + **navigation interactive dans les résultats** (clic sur un dossier pour l’ouvrir, `..` / `Backspace` pour remonter, clic sur un fichier pour l’ouvrir dans le lecteur).
   * **5 · Lecteur de fichier :** cases `[x]` Numéros de ligne, `[x]` Coloration syntaxique, `[ ]` Marqueurs Git.
   * **6 · Recherche :** motif + dossier racine + options `[ ]` Cachés, `[ ]` Sensible à la casse.
   * **7 · Moniteur système :** jauges visuelles + boutons cliquables (Pause/Reprendre, Intervalle `250ms` / `500ms` / `1s` / `2s`, Filtres Tout / CPU+RAM / Disques / Réseau).
   * **8 · Paramètres (`⚙`) :** réglage en direct de **Langue**, **Thème** (prévisualisation immédiate), **Mode VF** (`Désactivé` / `Sayf VF` / `VF Intégrale`), et interrupteurs des modules (`pkg`, `files`, `search`, `sys`) sauvegardés dans `config.toml`.
   * **9 · À propos (`sf info`) :** affichage de la fiche système et de l’épée *Sayf*.

---

## 6. Assistant de commandes en langage naturel (`sf ?` / `sf ask` / `sf aide`)

Objectif : quand l’utilisateur ne se souvient plus comment faire une action dans le terminal (« supprimer plusieurs fichiers », « mettre à jour tous les logiciels », « renommer tous les fichiers d’un dossier du plus vieux au plus récent en `Dossier1`, `Dossier2`… »), il décrit son besoin dans un champ de recherche et Sayf lui propose la **meilleure solution** adaptée à son OS, avec explication et aperçu avant exécution.

### Points d’entrée
* **CLI :** `sf ? "<demande>"` ou `sf ask "<demande>"` (en mode VF : `sf aide "<demande>"`), ou `sf ?` sans argument pour ouvrir le champ de recherche interactif.
* **Cockpit :** entrée dédiée **Assistant / Trouver une commande (`?`)** avec filtrage en direct au fil de la frappe.

### Moteur hybride en 3 niveaux (rapide, sûr, multi-OS)
1. **Niveau 1 — Commandes natives Sayf en priorité :**
   * Si la demande correspond à une capacité intégrée (ex. « mettre à jour tous les logiciels » → `sf u` / `sf maj`, « chercher du texte » → `sf f`, « voir la RAM » → `sf s`), proposer directement la commande Sayf avec bouton **[Exécuter dans Sayf]**.
2. **Niveau 2 — Recettes paramétriques hors-ligne & actions Rust sûres (0 ms, sans réseau) :**
   * Catalogue structuré d’intentions FR/EN (fichiers, renommage en lot, suppression sélective, recherche par taille/date, permissions, archives, réseau, Git, processus) qui extrait les paramètres de la phrase (préfixe `"Dossier"`, extension, motif, tri chronologique) et génère :
     * soit une **commande shell multi-OS** adaptée (`zsh`/`bash` sur macOS/Linux, `PowerShell` sur Windows) avec explication morceau par morceau,
     * soit une **action native Rust sécurisée** (ex. renommage chronologique `Dossier1`, `Dossier2`… avec gestion propre des espaces et préservation des extensions).
3. **Niveau 3 — Pont IA optionnel (`config.toml`) :**
   * Pour les demandes complexes hors catalogue, possibilité d’activer un moteur local (ex. `ollama`) ou externe configuré par l’utilisateur — toujours soumis aux mêmes garde-fous avant exécution.

### Garde-fous & expérience utilisateur (*Emotional Design*)
* **Classification du risque :** 🟢 lecture seule · 🟡 modification / renommage · 🔴 destructif (`rm`, écrasement).
* **Simulation obligatoire avant action (`--dry-run` visuel) :** pour un renommage ou une suppression multiple, afficher la table exacte `avant → après` ou la liste des fichiers ciblés avant toute confirmation (`O`).
* **Boutons rapides :** **[Prévisualiser]**, **[Copier (`Y`)]**, **[Exécuter (`O`)]**, et bascule de variante (`macOS / Linux / PowerShell`).

---

## 7. Fluidité au quotidien (*Emotional Design* & *Hooked*)

* **Enchaînement Recherche → Lecture → Diff Git dans le Cockpit :**
  * Depuis `sf f` (recherche), appuyer sur `Entrée` ou cliquer sur une ligne `fichier.rs:42` ouvre directement `sf c` centré sur la ligne `42`.
  * Depuis `sf l` (liste), appuyer sur `D` (ou cliquer sur un badge `M`) affiche immédiatement le `git diff` coloré du fichier.
* **Historique local récent :** mémoriser les 5 derniers dossiers, fichiers ou recherches dans `~/.local/state/sayf/` pour les rouvrir en un clic depuis l’accueil du Cockpit (*Investissement Hooked* sans encombrement).
* **Copie rapide en 1 touche (`Y`) via OSC 52 :** copier un chemin, une ligne de résultat ou une commande `--dry-run` dans le presse-papier du terminal (compatible SSH, sans outil externe).
* **Commande `sf doctor` (Diagnostic santé) :** vérifier en une seconde l’OS détecté, les gestionnaires disponibles (`nala`, `brew`, `mas`, `git`, `flatpak`…), la validité de `config.toml` et les mises à jour en attente, avec action guidée si un outil manque.

---

## 8. Robustesse technique & Performance

* **Autocomplétion shell (`sf completions zsh|bash|fish|pwsh`) :** générée via `clap_complete` (avec prise en charge des commandes VF si activées) pour compléter commandes et options avec `Tab`.
* **Tests de non-régression visuels automatisés :** transformer les captures de `docs/review/` en assertions de snapshot dans `cargo test` pour détecter toute régression d’affichage (notamment en `52×18`).
* **Parallélisation réelle de `sf f` :** passer de `WalkBuilder::build()` à `build_parallel()` dans [src/modules/search.rs](../src/modules/search.rs) pour accélérer la recherche sur les grands dépôts.

---

## 9. Distribution & Écosystème

* **`flake.nix` à la racine :** permettre d’installer et lancer Sayf directement via `nix run` sur NixOS et macOS.
* **Releases GitHub multi-OS & Homebrew Tap :** étendre [.github/workflows/ci.yml](../.github/workflows/ci.yml) lors d’un tag (`v0.2.0`) pour publier les archives Linux, macOS (`arm64` / `x86_64`) et Windows avec `SHA256SUMS` et formule Homebrew.

---

## 10. Garde-fous d’architecture pour l’implémentation

* **Découpage UI :** placer les nouveaux composants (cases à cocher, jauges, épée, modales) dans `src/ui/widgets.rs`, les états dans `src/ui/state.rs`, et le rendu dans `src/ui/render.rs`.
* **Zéro singleton mutable :** injecter `Config`, `Lang`, `Host` et les tables `i18n` par paramètre ; n’utiliser `std::sync::LazyLock` que pour les ressources statiques en lecture seule.
* **Tests obligatoires :** chaque écran, option, traduction et bascule VF doit être couvert par des tests unitaires `TestBackend` Ratatui, des tests CLI dans [tests/cli.rs](../tests/cli.rs) et le smoke test PTY [scripts/terminal_smoke.py](../scripts/terminal_smoke.py).

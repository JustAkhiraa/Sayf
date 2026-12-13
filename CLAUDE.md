# Constitution technique de Sayf

## Identité et contrat CLI

Sayf est un binaire Rust multicall pour Linux, macOS et Windows. Le nom Cargo est `sayf`, le raccourci principal est `sf`. Les deux noms partagent une seule implémentation. Une distribution peut livrer un exécutable et créer un alias ou un lien.
 
| Commande | Contrat |
| --- | --- |
| `sf` | Cockpit TUI plein écran utilisable au clavier et à la souris |
| `sf u [--dry-run]` | Mettre à jour le système et ses paquets via les moteurs configurés |
| `sf i <paquets…>`, `sf rm <paquets…>` | Installer ou supprimer des paquets, avec `--dry-run` et `--verbose` |
| `sf l [chemin]` | Lister avec icônes Nerd Font ou Unicode, tailles lisibles et statut Git |
| `sf c <fichier>` | Lire avec coloration syntaxique et numéros de ligne |
| `sf f <motif> [chemin]` | Chercher rapidement dans les noms et le contenu texte en respectant les exclusions |
| `sf s` | Suivre CPU, RAM, disques et réseau en temps réel |

Le mode Sniper privilégie les commandes à une ou deux lettres. Préserver la composabilité des sorties CLI, les codes de retour et les redirections. Réserver les détails bruts à `--verbose` ou au diagnostic d’une erreur.

## Plateformes et gestionnaires

`src/os.rs` détecte l’OS, lit `ID` et `ID_LIKE` dans `/etc/os-release` sous Linux et résout les exécutables disponibles. La famille reconnue est déterminée par l’identité de la distribution avant les héritages. Pour une plateforme inconnue, expliquer le blocage.

- Sayf prépare le plan sur Debian et Ubuntu. APT résout les dépendances et exécute les opérations, avec `--no-remove` pour les mises à jour et installations. Nala est facultatif via `SAYF_DEBIAN_BACKEND=nala` ou en l’absence de `apt-get`. Préserver les confirmations du gestionnaire et proposer Flatpak si disponible.
- NixOS utilise un flake explicitement configuré ou le profil utilisateur. Mettre à jour le flake puis reconstruire la génération ciblée. Le mode profil utilise `nix profile upgrade`.
- Arch préfère `paru`, avec repli sur `pacman`. Fedora utilise `dnf5`.
- macOS utilise `brew` et ajoute `mas` si disponible. Paralléliser uniquement les étapes indépendantes après validation des contraintes des moteurs.
- Windows utilise `winget` en mode silencieux sans interaction et ajoute `scoop` s’il est disponible. Appliquer le silence quand le moteur le propose et signaler ses limites.

Le module paquets construit un plan séparé de son exécution. Le mode `--dry-run` affiche le plan sans lancer de programme externe, écrire la configuration, télécharger ou demander d’élévation. Passer les arguments comme valeurs séparées. Toute exception nécessitant un interpréteur doit utiliser un script fixe et transmettre les entrées comme données. Respecter les échecs intermédiaires et conserver les diagnostics. Ne jamais présenter la mise à jour des paquets applicatifs comme une mise à jour de l’OS entier lorsque le moteur ne couvre pas celui-ci.

## Design Renaissance du Terminal

Dans `src/ui/`, privilégier les proportions harmonieuses, les cadres arrondis `╭─╮` et `╰─╯`, l’espacement, les symboles `✓ ⚡ ➜ ✗` et une hiérarchie lisible même sans couleurs. Selon les capacités du terminal, proposer un rendu TrueColor 24 bits ou une palette réduite. Prévoir un thème Obsidian sombre (`#0F111A`) et Papier chaud (`#FDF5E6`, texte `#1E293B`). Respecter `NO_COLOR`. Restaurer le terminal après une sortie ou une erreur. Donner des équivalents clavier aux actions souris.

## Architecture et configuration

- `src/main.rs` et `src/bin/sf.rs` délèguent la CLI au même code dans `src/lib.rs`.
- `src/os.rs` inventorie la plateforme et les exécutables. `src/config.rs` charge les préférences et crée les défauts au premier lancement normal.
- `src/modules/pkg.rs` planifie et exécute les opérations paquets. `src/modules/files.rs`, `search.rs` et `sys.rs` portent leurs domaines séparément.
- `src/ui/` gère les thèmes et le rendu. Les modules métier restent indépendants de Ratatui.
- La configuration par défaut est `~/.config/sayf/config.toml`, ou `%USERPROFILE%\.config\sayf\config.toml` sous Windows. Respecter `XDG_CONFIG_HOME` absolu quand présent. Conserver les préférences existantes et prévoir des interrupteurs indépendants par module. Les futures commandes personnalisées devront définir clairement leur contrat d’exécution.

## Qualité et périmètre v0.1

Rust idiomatique, erreurs typées avec `thiserror` lorsque nécessaire et contexte utilisateur avec `anyhow`. Pas de panique ni de `unwrap()` en production. Conserver les chemins natifs et les arguments système sous forme de `Path` et `OsStr`. Vérifier `cargo fmt --check`, `cargo check` et `cargo build` sans avertissement. Tester chaque OS avant de revendiquer son support opérationnel.

La v0.1 implémente les commandes `u`, `i`, `rm`, `l`, `c`, `f` et `s`. Le Cockpit ouvre les fonctions, recueille les paramètres et confirme les opérations sur les paquets avant leur exécution. Le moniteur affiche CPU, mémoire, disques et réseau, avec un mode `--once`. La liste détaillée inclut le statut Git et la lecture terminal la coloration syntaxique. Conserver les sorties brutes dans les pipes, l’annulation des lectures du Cockpit et la restauration du terminal. Consigner séparément les validations locales, les vérifications de compilation croisée et les tests réellement exécutés sur chaque OS dans `docs/VALIDATION.md`.


## Suivi et documentation demandés par l’utilisateur

Maintenir `docs/SUIVI.html` à chaque étape terminée, ainsi que `docs/GUIDE.html` pour l’utilisation et le fonctionnement du projet. Les sources sont `work/project-status.json`, `README.md` et `scripts/update_docs.py`. Régénérer les deux pages avec `python3 scripts/update_docs.py`, ou mettre à jour une étape avec `--set identifiant done "Résultat vérifié"`. Distinguer les étapes terminées, en cours, à faire et les validations externes. Ne jamais présenter comme exécuté un test qui a seulement été préparé ou compilé.

## Structure du code, Design Patterns & Singletons

- **Couches & découpage :** Garder `src/modules/` indépendant de `src/ui/`. Éviter les fichiers monolithiques : scinder `src/ui/mod.rs` en responsabilités claires (`state.rs`, `render.rs`, `widgets.rs`, `theme.rs`) à mesure que le Cockpit s’enrichit.
- **Patterns Rust imposés :**
  - *Command / Plan* (`UpdatePlan`, `Step`) pour séparer planification (`--dry-run`, aperçu Cockpit) et exécution.
  - *Strategy / Adapter* dans `src/os.rs` et `src/modules/pkg.rs` pour isoler les gestionnaires OS.
  - *State Machine* pure pour les vues du Cockpit (testable sur `TestBackend` Ratatui).
  - *RAII Guard* (`Drop`) pour restaurer le terminal et nettoyer les fichiers temporaires.
- **Singletons (règle stricte) :**
  - **Interdit** d’utiliser un singleton mutable (`static mut`, `OnceLock<Mutex<...>>`, état global) pour `Config`, `Host`, `Monitor` ou l’UI ; injecter les contextes explicitement par paramètre pour garder les tests isolés et déterministes.
  - **Autorisé uniquement** via `std::sync::LazyLock` immuable en lecture seule pour des caches statiques lourds (ex. `SyntaxSet` / `ThemeSet` de `syntect` dans `src/modules/files.rs`).

## Ergonomie produit & organisation (Norman, Hooked, PARA/GTD)

- **Emotional Design (Don Norman) :**
  - *Viscéral* : proportions harmonieuses, cadres `╭─╮`, marges internes, contrastes maîtrisés et lisibilité sans couleur.
  - *Comportemental* : réponse immédiate, actions annulables (`Échap`), raccourcis courts (`1`–`7`, CLI à 1–2 lettres), zéro friction.
  - *Réflexif* : transparence du plan d’action avant modification système, respect strict des pipes et de l’identité *Sayf*.
- **Hooked (Nir Eyal, usage éthique) :**
  - *Déclencheur* : entrée directe `sf` + messages guidant la prochaine étape utile (sans spam).
  - *Action* : friction minimale (valeurs par défaut sûres, tolérance aux espaces).
  - *Récompense variable* : résultats nets et rapides (synthèse Git par dossier, coloration, métriques live) procurant chasse d’information et maîtrise.
  - *Investissement* : personnalisation durable dans `config.toml` (`theme`, `[modules]`, futurs `[aliases]`).
- **Organisation & habitudes (PARA, GTD, Atomic Habits) :**
  - Garder la racine du dépôt propre (voir `RANGEMENT.md` : code actif à la racine, docs/suivi regroupés, pas de dossiers de session imbriqués ni d’archives brouillons).
  - Suivre les tâches via une boîte de capture unique (`work/project-status.json` → `SUIVI.html`) et valider chaque incrément par la boucle courte `fmt` → `clippy` → `test` → `update_docs.py`.

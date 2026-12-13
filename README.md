# Sayf

Sayf rassemble la gestion des paquets, la lecture et la recherche de fichiers et un moniteur système dans une interface de terminal. `sayf` et `sf` exposent les mêmes commandes.

## Installation en une commande

**macOS Intel et Apple Silicon, Linux x86-64 avec glibc** · Bash ou Zsh

```sh
curl -fsSL https://raw.githubusercontent.com/JustAkhiraa/Sayf/main/scripts/install.sh | sh && export PATH="$HOME/.local/share/sayf/bin:$PATH"
```

**Windows 64 bits** · PowerShell

```powershell
irm https://raw.githubusercontent.com/JustAkhiraa/Sayf/main/scripts/install.ps1 | iex
```

Tapez `sf` pour ouvrir le Cockpit, ou `sf i` pour choisir vos applications. L’installation récupère la version stable, vérifie son SHA-256 et ajoute le dossier utilisateur au PATH. Sur macOS et Linux, elle utilise curl et unzip ou Python 3. Sur Windows, elle utilise PowerShell et le dossier LocalAppData.

**Pour tout mettre à jour, tapez `sf u` ou choisissez 1 dans le Cockpit.** Avec les scripts officiels, Sayf vérifie aussi sa propre version stable, même après la vérification quotidienne. L’archive est contrôlée par SHA-256 et la nouvelle version entre en service au prochain lancement. Un échec de cette vérification est signalé séparément et laisse les mises à jour des paquets se poursuivre.

`sf u --dry-run` affiche le plan sans télécharger ni exécuter les commandes. `sf self-update` vérifie uniquement Sayf. `SAYF_NO_UPDATE=1` désactive les vérifications automatiques. Une installation Homebrew se met à jour avec Homebrew. Les compilations locales et les installations Cargo ne sont pas remplacées.

## Les premiers gestes

| Objectif | Raccourci |
| --- | --- |
| Comprendre l’écran | `?` ou `F12` pendant la saisie |
| Essayer sans risque | `D` à l’accueil, puis les flèches et Espace |
| Simplifier l’affichage | `,` à l’accueil ou `F10`, puis `1` et Entrée |
| Se concentrer | `F9` pour masquer ou retrouver les panneaux secondaires |
| Lire une définition | `F11` ou `G` à l’accueil |
| Épingler une action | La sélectionner puis appuyer sur `P`. Son numéro reste le même |
| Relire un bilan | `L` à l’accueil pour rechercher dans le dernier journal, Tab pour les retenus. `R` pour le reçu |
| Revenir | Échap ou un clic sur un écran précédent en haut |

Le menu Apparence permet aussi de régler l’espacement, la réduction des mouvements, le guide de ligne, la palette du terminal, les symboles simples et la célébration facultative. Entrée enregistre, Échap annule. Les touches de fonction peuvent nécessiter `Fn` sur certains claviers. Pour une navigation linéaire en texte simple, utilisez `sf simple`.

[Voir les 50 améliorations et leurs limites](docs/INTERFACE-0.4.md)

## Choisir ses applications

Dans le Cockpit, ouvrez **2 · Installer**. Votre sélection est vide au démarrage. Tapez un nom, même sans ponctuation, comme `paintnet`, `artcraft`, `proton` ou `localSend`. Les flèches déplacent la sélection. Espace ou un clic coche une ligne. Les choix sont conservés pendant la recherche.

| Touche | Action |
| --- | --- |
| Tab ou ← → | Changer de catégorie |
| F2 | Filtrer les logiciels libres |
| F3 | Voir la sélection ou revenir au catalogue |
| F4 | Saisir directement les noms de paquets |
| F5 | Comparer une liste et choisir de l’ajouter avec Entrée |
| F6 | Exporter la sélection vers un nouveau fichier TOML |
| F7 | Ouvrir le site officiel quand il est proposé |
| F8 | Afficher ou masquer la fiche et les alternatives locales |
| Ctrl+D | Limiter aux applications disponibles sur ce système |
| Ctrl+G | Effacer la catégorie |
| Ctrl+Z | Annuler les ajouts du dernier import |
| Ctrl+U | Effacer les filtres ou le chemin en cours de saisie |
| Entrée | Vérifier le plan avant de confirmer avec O |

La comparaison distingue les applications détectées localement, les applications compatibles dont la présence reste à vérifier et les choix manuels. Les alternatives ne sont jamais cochées automatiquement. Les détections varient selon le gestionnaire et ses droits. L’import ajoute les choix à la liste sans installer de programme.

Les listes utilisent des identifiants Sayf portables. Copiez le fichier sur l’autre ordinateur, appuyez sur F5 et indiquez son chemin. Les lignes [!] restent dans la liste et sont exclues du plan. F5 reconnaît aussi les fichiers DSC de type Microsoft.WinGet.DSC/WinGetPackage. Seuls les identifiants connus sont repris, sans exécuter les instructions DSC. L’import conserve vos choix et déduplique les applications.

Le catalogue utilise WinGet, Homebrew, Flatpak avec Flathub et une sélection de paquets natifs Linux. La disponibilité réelle dépend aussi des versions du système, des dépôts configurés et du matériel. Pour les entrées web ou les paquets absents du gestionnaire, le site officiel peut être ouvert avec F7.

## Suivre les mises à jour

Sur Mac, `sf u` et le Cockpit affichent la progression des étapes sélectionnées. Une ligne par étape indique les changements signalés par Homebrew et le Mac App Store. Le bilan peut afficher les versions ou l’espace libéré. « Aucun changement signalé » signifie que la commande a réussi sans indiquer de mise à jour. Sous Windows, WinGet affiche aussi sa progression compacte par défaut. Activez `4 · Détails` avant de confirmer ou lancez `sf u --verbose` pour voir le journal complet.

Sur **Debian et Ubuntu**, Sayf construit un plan et s’appuie sur APT pour résoudre les dépendances et appliquer les opérations. Nala est facultatif. `sf plan` interroge le simulateur APT sans élévation avec les index déjà présents. Le mode compact recalcule la prévision après actualisation des index. Pour les mises à jour et les installations, `--no-remove` bloque les retraits. Lors d’une suppression volontaire, vérifiez tous les noms et la taille installée avant de répondre. APT peut adapter son plan si l’état du système évolue.

La commande `SAYF_DEBIAN_BACKEND=nala sf u` sélectionne Nala s’il est installé. Flatpak reste une étape facultative. Sayf conserve les questions des gestionnaires. Les droits Flatpak restent visibles avec une légende pour les clés reconnues. Après mise à niveau, Sayf compare les versions prévues à l’inventaire dpkg lorsqu’il est disponible. Un tiret indique un résultat inconnu.

Dans le Cockpit, le dernier journal compact est limité à 1 200 lignes en mémoire. Les saisies ne sont pas capturées. Les sorties brutes des modes détaillés ne sont pas archivées. Le rappel de redémarrage apparaît uniquement après un signal explicite, jusqu’au prochain démarrage ou à sa fermeture avec `X`. Sayf ne redémarre jamais la machine.

## Fichiers et stockage

- `sf e notes.txt` ouvre un éditeur UTF-8. `Ctrl+S` enregistre et `Ctrl+Z` annule. Échap demande une deuxième pression pour abandonner des modifications. Depuis l’explorateur ou le lecteur, `E` ouvre le fichier courant. Le premier éditeur accepte jusqu’à 2 Mio. Il refuse les liens symboliques, les fins de ligne mélangées et les conflits avec une modification externe. L’écriture par remplacement préserve les permissions usuelles. Utilisez un éditeur spécialisé pour les métadonnées étendues.
- `sf du .` analyse les tailles logiques des dossiers en parallèle. Entrée descend, la flèche gauche remonte et Échap ferme. `U` lance cette vue depuis l’accueil ou l’explorateur. `sf du --once` affiche la liste sans interface interactive. Les liens symboliques sont ignorés et plusieurs liens physiques peuvent compter plusieurs fois.
- `sf z --add .` mémorise explicitement le dossier courant. `sf z projet` retrouve un chemin en privilégiant la fréquence et la récence. Sous Bash ou Zsh, utilisez `cd "$(sf z projet)"`. Sous PowerShell, utilisez `Set-Location -LiteralPath (sf z projet)`. Les chemins restent dans `directories.toml`, à côté de la configuration.

## Lire le moniteur

Dans `sf s`, Espace fige les courbes et les flèches gauche et droite parcourent les mesures CPU et mémoire synchronisées. `1` à `4` agrandissent le CPU, la mémoire, les disques ou le réseau. Échap revient à la vue précédente. `D` alterne entre le tri des volumes par espace libre et par nom.

`L` ouvre les dispositions et les seuils. Choisissez Bureau, Réseau ou votre vue personnalisée. `C`, `D` et `N` activent les panneaux, `O` change leur ordre et `S` mémorise la disposition. Validez avec Entrée. Les seuils restent inactifs tant que vous ne les réglez pas.

`P` affiche les cinq processus en tête pour le CPU, puis pour la mémoire, puis ferme la vue. `C` montre les cœurs. `Y` prépare un résumé pour un ticket. Lisez-le et appuyez de nouveau sur `Y` pour demander la copie au terminal. Le presse-papiers dépend de la prise en charge d’OSC 52.

## Installer sur macOS avec Homebrew

Avec Homebrew, lancez ces commandes dans le terminal.

```sh
brew tap justakhiraa/sayf https://github.com/JustAkhiraa/Sayf.git
brew install justakhiraa/sayf/sayf
sf --version
```

Homebrew installe `sf` et `sayf` dans son dossier de commandes. Tapez `sf` pour ouvrir le Cockpit.

Pour mettre à jour une installation Homebrew existante, lancez `brew update` puis `brew upgrade justakhiraa/sayf/sayf`.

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
| `sf f --literal 'note[1]' [chemin]` | Chercher le texte exact, crochets compris |
| `sf f --hidden 'motif' [chemin]` | Inclure les entrées masquées |
| `sf f --ext rs 'motif' [chemin]` | Rechercher uniquement dans les fichiers Rust |
| `sf s` | Ouvrir le moniteur CPU, mémoire, disques et réseau |
| `sf s --once` | Écrire un relevé texte unique |
| `sf s --interval 500` | Rafraîchir le moniteur toutes les 500 ms |
| `sf theme` | Afficher le thème actif |
| `sf theme parchment` | Enregistrer le thème clair Papier |
| `sf theme obsidian` | Enregistrer le thème sombre Obsidian |
| `sf theme contrast` | Enregistrer le thème Contraste fort |
| `sf theme mono` | Utiliser le thème Monochrome |
| `sf lang [code]` | Consulter ou changer la langue de l’interface et de l’aide |
| `sf fr on` | Activer les commandes françaises en mode mixte |
| `sf fr strict` | Exiger les formes françaises pour les commandes concernées |
| `sf ask « voir la RAM »` | Obtenir une suggestion de commande à partir d’une demande |
| `sf info` | Afficher la fiche système et la configuration active |
| `sf doctor` | Diagnostiquer la configuration et prévisualiser le plan de mise à jour |
| `sf doctor --updates` | Consulter les mises à jour disponibles via Homebrew, APT, Nala, pacman, DNF ou WinGet |
| `sf completions zsh` | Générer les complétions pour zsh, bash, fish ou powershell |

`--verbose` / `-v` affiche la sortie des gestionnaires pour `u`, `i` et `rm`. `--dry-run` construit seulement le plan : aucune commande externe lancée, aucune configuration créée, aucun téléchargement ni élévation de privilèges.

La suppression peut inclure les dépendances devenues inutiles selon le gestionnaire (`apt-get remove --autoremove`, `nala remove --autoremove`, `pacman -Rs`, `paru -Rs`). Relire le plan avant de l’exécuter.

Sur Arch, Sayf utilise `paru`, `yay` ou `pacman` dans cet ordre. Sur Fedora, il essaie `dnf5` puis `dnf`. Sur macOS, `sf u` inclut `brew cleanup` après la mise à jour. La recherche traite plusieurs fichiers en parallèle. L’ordre des résultats entre les fichiers peut varier.

## Cockpit

L’accueil regroupe les actions en trois sections. Utilisez `↑`, `↓` ou `Tab` pour choisir, puis `Entrée` pour ouvrir. Vous pouvez aussi cliquer sur une action ou taper son chiffre de `1` à `9`. Le repère `›` indique l’action sélectionnée, même sans couleurs. Sur un terminal large, un panneau explique ce que chaque action permet de faire.

- **Guide.** `F1` ouvre un parcours en quatre écrans. Dans Paramètres, `G` active les indications contextuelles.
- **Favoris.** Dans l’explorateur ou les résultats, `B` ajoute ou retire la sélection. Dans l’explorateur, `Maj+B` ajoute ou retire le dossier courant. Depuis l’accueil, `F2` affiche les favoris enregistrés. `B` ou `Suppr` y retire un raccourci sans effacer le fichier ou le dossier.
- **Thèmes.** Dans Paramètres, `T` ouvre le sélecteur. Les 20 thèmes sont classés par famille, avec 9 sombres, 7 clairs et 4 à contraste renforcé ou monochromes. `←` et `→` filtrent les familles. `S` alterne entre le classement par famille et le tri de A à Z. `↑` et `↓` changent l’aperçu. `Entrée` enregistre le choix et `Échap` annule. Tapez `sf theme --help` pour les identifiants en ligne de commande.
- Saisir un chemin ou une expression, puis valider avec `Entrée`. Les chemins peuvent contenir des espaces. `Ctrl+U` efface la saisie ; le collage est accepté.
- Dans l’explorateur, `Entrée` ou un clic ouvre un dossier ou un fichier. `Retour arrière` remonte et `A` bascule les fichiers masqués. `D` ouvre le diff Git du fichier sélectionné, `T` l’arborescence et `L` la liste détaillée.
- Dans l’explorateur, `/` filtre les noms à mesure que vous tapez. `Entrée` garde le filtre et `Échap` annule la saisie. `S` change le tri entre nom, taille, date de modification et extension.
- La recherche du Cockpit utilise le texte simple par défaut. `Ctrl+E` active les expressions régulières. `Tab` sélectionne le champ du dossier, `Ctrl+G` inclut les entrées masquées et `Ctrl+R` ignore la casse et `Ctrl+T` filtre par extension.
- Ouvrez un résultat avec `Entrée` ou un clic. Le lecteur marque la ligne trouvée d’un `›` et montre jusqu’à trois lignes avant celle-ci. `Échap` retrouve le résultat sélectionné. Un second `Échap` permet de modifier la recherche en conservant le texte saisi.
- Le lecteur affiche les longues lignes sur plusieurs rangées. Appuyez sur `L` pour limiter la largeur à 72 colonnes ou sur `W` pour basculer entre le retour à la ligne et le défilement horizontal. Avant d’ouvrir un fichier, `Ctrl+N`, `Ctrl+K` et `Ctrl+G` règlent les numéros, la coloration et les marqueurs Git.
- Dans le lecteur, `/` ou `Ctrl+F` cherche du texte dans l’aperçu ouvert, en ignorant la casse. `Entrée` lance la recherche, `n` passe à l’occurrence suivante et `N` revient à la précédente. Le compteur indique votre position parmi les résultats. Pour effacer la recherche, ouvrez-la de nouveau et validez un champ vide.
- Depuis l’accueil, `Ctrl+P` ouvre la recherche rapide de commandes et `H` affiche les fichiers récents. `Y` copie depuis les résultats ou un aperçu dans les terminaux compatibles OSC 52.
- `Échap` revient au menu ou annule une lecture/recherche en cours. `Q` quitte le menu et revient en arrière depuis une vue de résultats. Dans une saisie, `q` est une lettre ordinaire.
- Les flèches et `Page préc.` / `Page suiv.` font défiler les résultats. `←` / `→` permettent de lire les lignes longues. La molette fait défiler verticalement.
- Une opération sur les paquets présente un plan numéroté. Depuis la simulation, `Échap` revient au plan avec ses options. **`O` ou le bouton « Exécuter » lance l’opération** uniquement lorsque la simulation est désactivée. Le bilan indique le nombre d’étapes réussies. En cas d’échec, le Cockpit affiche aussi les 20 dernières lignes de la sortie d’erreur.
- Dans le moniteur, les jauges CPU et mémoire affichent les valeurs actuelles et, si la place le permet, les dernières mesures. La vue d’ensemble regroupe les interfaces au repos. Ouvrez la vue Réseau avec `F` pour les afficher individuellement. `Espace` met les mesures en pause ou les reprend. `I` change l’intervalle et `F` change le filtre. Les flèches permettent de parcourir les mesures. `Ctrl+C` quitte l’application en restaurant les réglages du terminal.

Le Cockpit nécessite au moins 52 colonnes et 18 lignes. Les aperçus de fichiers et de résultats sont limités à 512 Kio ; utiliser la CLI pour une sortie complète. La recherche et les lectures s’exécutent en arrière-plan pour conserver la navigation et l’annulation.

## Fichiers et sorties

Dans une redirection, `sf l` produit uniquement les noms et `sf c` conserve les octets d’origine. Les options `--long`, `--number` et `--color` permettent de demander une présentation explicite. `NO_COLOR` non vide désactive les couleurs, même avec `--color always`.

Dans le terminal, `sf l` souligne visuellement les dossiers et les icônes par la couleur. `sf f` met en évidence le chemin des résultats à côté de l’extrait trouvé. Les commandes de gestion des paquets distinguent les étapes `➜` des opérations réussies `✓`. En simulation, chaque description précède la commande correspondante sur sa propre ligne.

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

L’assistant accessible par `sf ask` ou `A` dans le Cockpit utilise un catalogue local. Aucune installation ni configuration supplémentaire n’est requise. Pour les opérations sur les paquets, il propose la simulation. Une demande hors catalogue reçoit une réponse sans commande générée. Les aperçus sur fichiers examinent les fichiers ordinaires visibles du dossier indiqué.

```sh
sf ask "renommer les fichiers" --directory . --prefix Photo --select '\.jpg$'
sf ask "supprimer les fichiers" --directory . --select '\.tmp$'
```

## Configuration

Le premier lancement normal crée `~/.config/sayf/config.toml` (sur Windows : `%USERPROFILE%\.config\sayf\config.toml`). Un `XDG_CONFIG_HOME` absolu remplace ce répertoire de base. Un [modèle commenté](config.example.toml) montre les options disponibles. `sf theme` affiche la valeur active sans créer de fichier. Les valeurs du thème sont `obsidian`, `parchment`, `contrast` et `mono`. Le mode guidé et les favoris sont enregistrés dans le même fichier. Les réglages du Cockpit s’appliquent après validation.

La section `[aliases]` permet de créer des raccourcis vers les commandes intégrées. Avec `ll = ["l", "-l"]`, `sf ll Documents` équivaut à `sf l -l Documents`. Chaque argument occupe une entrée du tableau, y compris les chemins contenant des espaces. Les commandes intégrées restent prioritaires. Sayf ajoute les arguments saisis après ceux du tableau et applique les validations de la commande d’origine.

```toml
theme = "obsidian" # sf theme --help pour tous les noms
guided = false
favorites = []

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
| Debian / Ubuntu | APT ou Nala | APT par défaut, puis Flatpak si disponible |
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

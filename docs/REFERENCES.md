# Références techniques

| Projet | Point étudié | Application dans Sayf |
| --- | --- | --- |
| [eza](https://github.com/eza-community/eza) | Présentation des métadonnées et distinction des types d’entrées | Tailles lisibles et symboles en terminal. Statut Git lu avec le format porcelain, sans modifier l’index. |
| [bat](https://github.com/sharkdp/bat/blob/master/README.md) | Lecture enrichie et options de présentation | Numéros de ligne en terminal et copie brute dans les pipes. Coloration syntaxique avec Syntect. |
| [fd](https://github.com/sharkdp/fd/blob/master/src/config.rs) | Réglages des fichiers cachés, exclusions et symlinks | Recherche sur le nom, masquage par défaut et exclusion des liens du parcours du contenu. |
| [ripgrep](https://github.com/BurntSushi/ripgrep/blob/master/GUIDE.md) | Expressions régulières et filtrage du parcours | Bibliothèque Rust `ignore`, synthèse chemin et numéro de ligne, arrêt de la lecture à la détection d’un octet NUL. |
| [btop](https://github.com/aristocratos/btop) | Moniteur CPU, mémoire, disques et réseau | Vue système rafraîchie avec sysinfo. |
| [duf](https://github.com/muesli/duf) | Présentation et regroupement des volumes multiplateformes | Occupation et capacité des volumes dans la vue système. |

Les pages publiques ont été consultées depuis GitHub. Le clonage depuis le terminal a échoué à la résolution de `github.com`. Le code des commandes est développé dans le projet Sayf.

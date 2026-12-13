# Sayf 0.4.0 · Les 50 améliorations

Les raccourcis sont indiqués en majuscules pour la lecture. Utilisez les lettres minuscules dans le terminal. Les opérations sensibles restent soumises à confirmation dans le Cockpit.

| N° | Fonction | Pour l’essayer |
| --- | --- | --- |
| 1 | Plan regroupé | Le plan APT et la confirmation reconnue de Nala rassemblent les totaux. Sur une fenêtre étroite les valeurs passent sur plusieurs lignes. |
| 2 | Paquets retenus | L puis Tab après retour au Cockpit. Un motif inconnu reste explicite. Le journal est borné. |
| 3 | Question en attente | Les invites reconnues sur la sortie Linux suspendent la progression et annoncent « À toi de répondre ». Les demandes sudo restent sous le contrôle du système. |
| 4 | Suppressions | Les noms restent visibles. APT affiche la taille installée quand dpkg la fournit. Nala conserve les champs de chaque ligne. |
| 5 | Concentration | F9 masque les distractions de l’accueil, du catalogue, du moniteur et du pied de page. Les alertes restent lisibles. |
| 6 | Accueil simplifié | F10 puis 1 et Entrée affichent Entretenir, Installer, Explorer. Les numéros 1 à 9 restent accessibles. |
| 7 | Comparaison | F5 lance une détection locale sans installation. La présence non confirmée est distincte de la compatibilité. |
| 8 | Historique du moniteur | Espace, puis flèches gauche et droite pour lire le CPU et la RAM à la même date relative. |
| 9 | Diagnostic | En cas d’erreur dans le Cockpit, lire le motif, le nombre d’étapes réussies et l’action conseillée. Les détails dépendent du gestionnaire. |
| 10 | Signature | Le trait incliné marque les titres, le choix actif et le bout de la jauge macOS. |
| 11 | Bilan | Les versions prévues et observées sont distinguées. Un tiret remplace une donnée non disponible. |
| 12 | Version modifiée | Le suffixe modifié est souligné en couleur dans les lignes APT, Nala et WinGet reconnues. |
| 13 | Journal | L ouvre les dernières lignes du gestionnaire en mémoire. Taper un terme filtre les lignes. Quitter Sayf efface le journal. |
| 14 | Activité | Une durée sans sortie apparaît sur une étape macOS silencieuse ou une ligne de progression Linux active. Aucune durée restante n’est calculée. |
| 15 | Transfert | La ligne WinGet ou Flatpak reprend le volume et le débit quand le gestionnaire les fournit dans un format reconnu. |
| 16 | Redémarrage | Un signal explicite en mode compact déclenche le rappel au retour. X le ferme. Un nouveau démarrage le rend caduc. |
| 17 | Fiche d’application | F8 bascule entre la liste et la fiche sur petit écran. Sur grand écran les deux cohabitent. |
| 18 | Raison du résultat | Le mot recherché ressort dans le nom, la catégorie, les mots-clés ou l’identifiant. Les accents français usuels sont tolérés. |
| 19 | Alternatives | Une application indisponible peut proposer des choix de même usage. Aucun remplacement automatique. |
| 20 | Filtres | Cliquer sur un filtre actif pour le retirer. F2, Ctrl+D et Ctrl+G agissent séparément. La recherche affiche le nombre de résultats. |
| 21 | Panier | Les trois derniers choix et le nombre restant s’affichent sous les résultats. |
| 22 | Doublons | L’import compte ajouts, doublons et incompatibilités. Ctrl+Z retire les ajouts encore présents. |
| 23 | Dépendances | Les liens explicites entre applications et environnements Flatpak reconnus sont indentés. Les lignes sans relation certaine restent séparées. |
| 24 | Autorisations | Une légende complète les droits bruts reconnus pour le réseau, les fichiers et les communications entre applications. |
| 25 | Dispositions | L dans le moniteur ouvre Bureau, Réseau et Ma vue. S mémorise l’ordre et la visibilité, Entrée valide. |
| 26 | Zoom | 1 à 4 agrandissent un panneau. Échap revient à la vue précédente. |
| 27 | Échelle de temps | La durée sous le graphique correspond aux échantillons visibles et à leurs horodatages. Une pause ne fabrique aucune donnée. |
| 28 | Disques | D alterne entre le nom et les octets libres. Le pourcentage indique la part utilisée. |
| 29 | Réseau | Les flux entrant et sortant se rejoignent sur un axe commun, avec la même échelle. |
| 30 | Processus | P active le classement CPU, mémoire ou masqué. Cinq noms au maximum, sans arguments ni action d’arrêt. |
| 31 | Seuil | Dans L, les touches + et - règlent le seuil commun CPU et mémoire. 0 le coupe. Une pause interrompt le décompte. |
| 32 | Résumé privé | Y affiche les mesures à copier. Une deuxième pression demande la copie au terminal. Aucun envoi. |
| 33 | Retour au point de départ | Échap retrouve la sélection et la recherche après lecture. La liste du catalogue reste en mémoire pendant la vérification. |
| 34 | Fil d’Ariane | Cliquer sur Accueil ou le niveau précédent lorsqu’il s’affiche. Les cases du catalogue sont conservées. |
| 35 | Aide | ? ou F12 affiche les raccourcis du contexte en reprenant les commandes du pied de page. |
| 36 | Action favorite | P à l’accueil épingle ou détache le choix. Son numéro d’origine ne change pas. |
| 37 | Commande réelle | L’écran de confirmation indique le programme, ses arguments, son effet et les droits prévisibles. |
| 38 | Démo | D à l’accueil ouvre trois applications fictives. Espace coche, Entrée récapitule et Échap ferme. |
| 39 | Mode linéaire | sf simple propose des choix numérotés et une confirmation en texte simple. Un flux redirigé affiche le menu puis quitte. |
| 40 | Densité | F10 puis 2 alterne les trois espacements du menu. Les petites fenêtres gardent les actions accessibles. |
| 41 | Guide de ligne | F10 puis 4 souligne une ligne de référence dans le lecteur sans changer la couleur du code. |
| 42 | Mouvement réduit | F10 puis 3 limite les mises à jour visuelles dans le Cockpit. Les alertes, les questions et les valeurs restent visibles. |
| 43 | Noms longs | Les noms de fichiers et d’applications gardent leur début et leur fin. F8 révèle le chemin dans l’explorateur ou les résultats. |
| 44 | Lexique | F11 ouvre les définitions locales. |
| 45 | Comparaison des thèmes | C dans le sélecteur montre une même scène avec les deux palettes. Tab alterne sur petit écran. |
| 46 | Couleurs du terminal | F10 puis 5 prévisualise un fond et un texte hérités du terminal avec deux accents ANSI. |
| 47 | Compatibilité | La page F10 montre des symboles et une jauge. 6 active la variante simple du Cockpit. Entrée valide. |
| 48 | Reçu | R sur l’accueil résume les étapes, la durée et les suites à donner. Y demande une copie du texte pour impression. |
| 49 | Activité par cœur | C dans le moniteur donne un symbole et un pourcentage par cœur mesuré. |
| 50 | Constellation | F10 puis 7 active un motif unique après une réussite sans alerte. Il reste désactivé en mode calme. |

Les essais automatiques utilisent des gestionnaires simulés pour les opérations qui modifieraient la machine. Les formats de sortie et les autorisations dépendent des versions des gestionnaires. La comparaison de performances avec les utilitaires d’origine reste à mesurer.

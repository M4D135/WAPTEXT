# Recette Windows de WAPTEXT 3.5-5

Le 29 décembre 2026, [GitHub Actions sur Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52480875373) a construit le [code 200408c](https://github.com/M4D135/WAPTEXT/commit/200408c). Le [test sur le bureau Windows](https://github.com/M4D135/WAPTEXT/actions/runs/52483656345) réutilise le ZIP issu de cette compilation. Depuis la compilation, seuls la documentation et le script de recette ont changé. Le [premier essai du ZIP](https://github.com/M4D135/WAPTEXT/actions/runs/52482711533) a précédé l’ajout du scénario de réimport au script. La [recette précédente](https://github.com/M4D135/WAPTEXT/blob/v3.5-4/docs/RECETTE-WINDOWS.md) reste disponible.

## Reproduire le test du ZIP

Dans **Actions → WAPTEXT Windows x64 DEV**, choisir la branche de développement. Lancer le workflow en laissant le champ `portable_run` vide. Après la construction, lancer le même workflow avec le numéro de cette exécution dans `portable_run`. Les artefacts sont conservés sept jours. Le contrôle vérifie la provenance et le SHA-256 avant extraction. Le [script de bureau](../Tests/bureau-portable.ps1) exige le profil Windows éphémère du runner GitHub.

1. Vérifier le marqueur portable et l’absence de fichier maître dans le ZIP extrait. Lancer `WAPTEXT.exe --verifier --outil Pack`. Le signal WebView2 est arrivé en 5 509 ms, lancement du processus compris. Cette sonde laisse le dossier sans fichier maître.
2. Ouvrir `Config/WAPTEXT-Config.exe`. Choisir **Fichiers** pour charger le CSV d’exemple puis une configuration JSON fictive. Cette dernière situe la préproduction BB sous l’unité du site AA. Le test ne renseigne aucun rattachement à la main.
3. Cliquer sur **Analyser la sélection**, puis utiliser **Exporter le ZIP** et **Créer WAPTEXT-Master.json** dans un dossier vide dont le chemin contient un espace. Vérifier les deux chemins affichés dans **Fichier relu et vérifié**, la présence des fichiers et celle du bouton **Ouvrir le dossier**. L’ouverture de l’Explorateur reste à contrôler manuellement.
4. Comparer les empreintes des deux JSON, celui du ZIP et celui enregistré seul. Elles sont identiques. Vérifier les trois fiches, la latitude 46,5 du site AA, le service 015, le rattachement de BB à AA et le service de préproduction 007. Les chemins d’annuaire et les sections brutes de la source doivent rester absents.
5. Ouvrir la console, choisir **Sombre** puis la fermer. Contrôler que le fichier maître apparaît au côté du programme sans export. Relancer la console et importer les deux sources dans **Configuration portable**. Attendre le code BB dans l’aperçu puis cliquer sur **Enregistrer dans ce dossier portable**. Vérifier les trois fiches, les services, les coordonnées, le rattachement et la conservation du thème.
6. Déplacer la préproduction dans une unité sans parent codé et changer son service de 007 à 008 dans la source fictive. Réimporter les deux fichiers et enregistrer sans saisir la destination. Contrôler à la fois le service 008, la liaison de BB à AA et le thème sombre. Vérifier le service permet de distinguer le nouveau résultat du fichier précédent, qui compte lui aussi trois fiches.
7. Rouvrir la console, choisir **Clair** et la fermer. Relire le thème et le rattachement dans le fichier maître. Vérifier le mode portable, les trois sites et la préproduction avec `waptext-cli.exe --json --config`.

## Vérifications complémentaires

Un second banc sous **Windows 11 x64** a exécuté le même ZIP dans un dossier temporaire isolé. Dans la console, les deux imports ont conservé les coordonnées et le lien de BB vers AA. Après changement du thème et réouverture, le service 008, le rattachement et les trois sites ont été relus sur disque. La CLI a retrouvé la préproduction et réussi les 16 recettes de démonstration. Sur ce PC, le premier essai avait lu le fichier au moment de son remplacement. Le pilote de test attend maintenant la fin de l’écriture et vérifie la nouvelle valeur.

Sur ce second banc, l’automatisation n’a pas retrouvé le sélecteur après le clic sur **Fichiers** dans WAPTEXT Config. Les deux exports de Config sont vérifiés sur le bureau GitHub. Un essai manuel reste à faire sur le second banc. Les imports de la console y utilisent un autre sélecteur et ont abouti.

| Environnement | Résultats |
| --- | --- |
| Windows x64, construction | 444 tests Rust réussis, tous programmes confondus. Contrôle de compilation de toutes les cibles. Cinq avertissements de fonctions inutilisées dans la bibliothèque de test. |
| Windows x64, adaptateurs | Sept tests Python des horaires, contrôle des cinq points d’entrée de l’adaptateur sur processus simulés, quatre aperçus horaires. Contrôle du marqueur neuf, des JSON v1 à v3, d’une archive antérieure et du refus sans repli. |
| Windows x64, interface | 42 suites JavaScript, dont les parcours Chromium hors ligne, l’enregistrement automatique, les quatre reçus d’export, les filtres par site et les transferts de sélection. Ces parcours utilisent des réponses simulées. |
| macOS | 373 tests de bibliothèque, 32 du préparateur et 42 suites JavaScript. Contrôle du préparateur dans Chromium. Six ordres de lecture pour deux formats de configuration. Pour chaque combinaison, comparaison des JSON, relecture par la CLI et contrôle du retrait de la configuration. |
| Archive | Vérification indépendante des 34 fichiers du ZIP. Trois exécutables, deux chargeurs WebView2 vérifiés, ressources, licences, marqueur, exemples, 16 recettes et trois rapports. Absence de configuration active et d’installateur. |

## Temps de calcul

Dans la CLI Windows, trois séries de 50 mesures après cinq échauffements sur 2 844 postes fictifs en mémoire. Les couples indiquent la médiane et le 95ᵉ percentile en microsecondes. Le réseau et le rendu de la fenêtre sont exclus. Les relevés complets se trouvent dans `Banc`.

| Opération | Série 1 | Série 2 | Série 3 |
| --- | ---: | ---: | ---: |
| Filtre cumulatif | 683,5 / 740 | 682 / 713 | 668,5 / 733 |
| Répartition des sites | 534 / 573 | 342,5 / 376 | 327 / 362 |
| Plan de vagues | 3 745,5 / 4 591 | 4 019 / 5 517 | 3 857 / 4 816 |

Les 16 recettes ont réussi et `selection.audit` a retrouvé 1 896 fiches prêtes. Le catalogue des commandes a été comparé au fichier de référence.

Sur macOS arm64, le [banc des vues](../Tests/bench-vues.js) a exécuté vingt cycles dans Chromium 159, sur 3 000 postes synthétiques, sans erreur. Les médianes et 95ᵉ percentiles sont de 30,4 et 40 ms pour le filtre, 35,5 et 45,3 ms pour la pagination, 33,3 et 34,2 ms pour l’ouverture de fiche. Ces mesures concernent le navigateur hors ligne avec un moteur simulé.

## Limites

Les tests utilisent des postes fictifs. Aucun accès au parc ni déploiement. La signature WAPT, la lecture de la file et des journaux sur un agent réel, le client installé dans un dossier personnalisé, les délégations d’annuaire et les effets d’une campagne restent à vérifier sur un banc adapté. Consulter la [matrice de parité](PARITE.md).

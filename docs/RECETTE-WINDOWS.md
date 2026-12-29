# Recette Windows de WAPTEXT 3.5-6

Le 29 décembre 2026, [GitHub Actions sur Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52485788404) a construit le [code 01abba1](https://github.com/M4D135/WAPTEXT/commit/01abba1). Le [test sur le bureau Windows](https://github.com/M4D135/WAPTEXT/actions/runs/52487665133) réutilise le ZIP issu de cette compilation. La [recette 3.5-5](https://github.com/M4D135/WAPTEXT/blob/v3.5-5/docs/RECETTE-WINDOWS.md) reste disponible.

## Cas du réimport sans destination

Le dossier connaît déjà le lien **BB → AA**. Le nouveau fichier situe BB hors de toute unité parente codée et change son service de 007 à 008. Ces deux changements permettent de vérifier simultanément que l’export a lu les nouvelles sources et repris le lien du dossier. Les essais utilisent un CSV de lieux et une configuration fictive. Aucune destination n’est saisie pendant le scénario.

## Reproduire le test du ZIP

Dans **Actions → WAPTEXT Windows x64 DEV**, choisir la branche de développement. Lancer le workflow en laissant le champ `portable_run` vide. Après la construction, lancer le même workflow avec le numéro de cette exécution dans `portable_run`. Les artefacts sont conservés sept jours. Le contrôle vérifie la provenance et le SHA-256 avant extraction. Le [script de bureau](../Tests/bureau-portable.ps1) exige le profil Windows éphémère du runner GitHub.

1. Vérifier le marqueur portable et l’absence de fichier maître dans le ZIP extrait. Lancer `WAPTEXT.exe --verifier --outil Pack`. Le signal WebView2 est arrivé en 5 220 ms, lancement du processus compris. Cette sonde laisse le dossier sans fichier maître.
2. Ouvrir `Config/WAPTEXT-Config.exe`. Choisir **Fichiers** pour charger le CSV d’exemple puis une configuration JSON fictive. Cette dernière situe la préproduction BB sous l’unité du site AA. Le test ne renseigne aucun rattachement à la main.
3. Cliquer sur **Analyser la sélection**, puis utiliser **Exporter le ZIP** et **Créer WAPTEXT-Master.json** dans un dossier vide dont le chemin contient un espace. Vérifier les deux chemins affichés dans **Fichier relu et vérifié**, la présence des fichiers et celle du bouton **Ouvrir le dossier**. L’ouverture de l’Explorateur reste à contrôler manuellement.
4. Comparer les empreintes des deux JSON, celui du ZIP et celui enregistré seul. Elles sont identiques. Vérifier les trois fiches, la latitude 46,5 du site AA, le service 015, le rattachement de BB à AA et le service de préproduction 007. Les chemins d’annuaire et les sections brutes de la source doivent rester absents.
5. Ouvrir la console, choisir **Sombre** puis la fermer. Contrôler que le fichier maître apparaît au côté du programme sans export. Relancer la console et importer les deux sources dans **Configuration portable**. Attendre le code BB dans l’aperçu puis cliquer sur **Enregistrer dans ce dossier portable**. Vérifier les trois fiches, les services, les coordonnées, le rattachement et la conservation du thème.
6. Modifier la source comme indiqué ci-dessus. Reprendre le CSV et le fichier de codes dans WAPTEXT Config, puis dans la console. **Dans les deux cas, créer les copies JSON et ZIP avant d’enregistrer dans le dossier.** Vérifier les octets du maître de chaque paire, le lien BB → AA, le service 008 et les trois sites. Contrôler aussi le fichier de sites inclus dans chaque ZIP. L’empreinte du fichier actif doit rester inchangée après les exports.
7. Enregistrer directement dans la console. Vérifier le nouveau service et le rattachement, puis relancer, choisir **Clair** et fermer la console. Relire le thème et le lien sur disque. Avec `waptext-cli.exe --json --config`, contrôler le mode portable, les trois sites et la préproduction.

## Vérifications complémentaires

Sur un second PC sous Windows 11 x64, la console a réimporté les deux fichiers sans saisie de la destination. Avant l’enregistrement direct, les copies JSON et ZIP ont conservé le lien et le service actualisé. Le fichier actif est resté intact. Après enregistrement et réouverture, le lien et le nouveau service ont été relus. Les 16 recettes CLI ont réussi. Sur ce PC, l’automatisation de WAPTEXT Config n’a pas retrouvé le sélecteur après le clic sur « Fichiers ». Les exports de Config ont été validés sur le bureau Windows de GitHub.

| Environnement | Résultats |
| --- | --- |
| Windows x64, construction | 448 tests Rust réussis, tous programmes confondus. Contrôle de compilation de toutes les cibles. Cinq avertissements de fonctions inutilisées dans la bibliothèque de test. |
| Windows x64, adaptateurs | Sept tests Python des horaires, contrôle des cinq points d’entrée de l’adaptateur sur processus simulés, quatre aperçus horaires. Contrôle du marqueur neuf, des JSON v1 à v3, d’une archive antérieure et du refus sans repli. |
| Windows x64, interface | 42 suites JavaScript, dont les parcours Chromium hors ligne, l’enregistrement automatique, les quatre reçus d’export, les filtres par site et les transferts de sélection. Ces parcours utilisent des réponses simulées. |
| macOS | 376 tests de bibliothèque, 33 du préparateur et 42 suites JavaScript. Contrôle du préparateur dans Chromium, avec un fichier maître dans le dossier portable et révision du choix manuel. Six ordres de lecture pour deux formats de configuration. Pour chaque combinaison, comparaison des JSON, relecture par la CLI et contrôle du retrait de la configuration. |
| Archive | Vérification indépendante des 34 fichiers du ZIP. Trois exécutables, deux chargeurs WebView2 vérifiés, ressources, licences, marqueur, exemples, 16 recettes et trois rapports. Absence de configuration active et d’installateur. |

## Temps de calcul

Dans la CLI Windows, trois séries de 50 mesures après cinq échauffements sur 2 844 postes fictifs en mémoire. Les couples indiquent la médiane et le 95ᵉ percentile en microsecondes. Le réseau et le rendu de la fenêtre sont exclus. Les relevés complets se trouvent dans `Banc`.

| Opération | Série 1 | Série 2 | Série 3 |
| --- | ---: | ---: | ---: |
| Filtre cumulatif | 610,5 / 730 | 628,5 / 952 | 592,5 / 684 |
| Répartition des sites | 301 / 326 | 301 / 336 | 298 / 339 |
| Plan de vagues | 2 965,5 / 3 364 | 2 941 / 3 593 | 2 992 / 3 385 |

Les 16 recettes ont réussi et `selection.audit` a retrouvé 1 896 fiches prêtes. Le catalogue des commandes a été comparé au fichier de référence.

Sur macOS arm64, le [banc des vues](../Tests/bench-vues.js) a exécuté vingt cycles dans Chromium 159, sur 3 000 postes synthétiques, sans erreur. Les médianes et 95ᵉ percentiles sont de 31,8 et 34,8 ms pour le filtre, 40,1 et 47,1 ms pour la pagination, 33,3 et 34,2 ms pour l’ouverture de fiche. Ces mesures concernent le navigateur hors ligne avec un moteur simulé.

## Limites

Les tests utilisent des postes fictifs. Aucun accès au parc ni déploiement. La signature WAPT, la lecture de la file et des journaux sur un agent réel, le client installé dans un dossier personnalisé, les délégations d’annuaire et les effets d’une campagne restent à vérifier sur un banc adapté. Consulter la [matrice de parité](PARITE.md).

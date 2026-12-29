# Recette Windows de WAPTEXT 3.5-7

Le 29 décembre 2026, [GitHub Actions sur Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52491841109) a construit le [code a81b560](https://github.com/M4D135/WAPTEXT/commit/a81b560). Le [test sur le bureau Windows](https://github.com/M4D135/WAPTEXT/actions/runs/52494194635) réutilise le ZIP issu de cette compilation. La [recette 3.5-6](https://github.com/M4D135/WAPTEXT/blob/v3.5-6/docs/RECETTE-WINDOWS.md) reste disponible.

## Premier import et réimport sans destination

Le premier CSV ne comporte aucun identifiant renseigné. La colonne `VilleId` contient le nom de la commune. Le lieu fictif Aalys porte les alias Campus et Siege. La configuration déclare BB et son service 007, sans parent codé. Le préfixe unique du siège donne AA. Vérifier le lien **BB → AA** sans renseigner de destination.

Le second CSV retire l’alias Siege. Le service passe de 007 à 008. Ces deux changements permettent de vérifier que la copie utilise les nouvelles sources et retrouve le rattachement déjà enregistré dans le dossier.

## Reproduire le test du ZIP

Dans **Actions → WAPTEXT Windows x64 DEV**, choisir la branche de développement. Lancer le workflow en laissant le champ `portable_run` vide. Après la construction, lancer le même workflow avec le numéro de cette exécution dans `portable_run`. Les artefacts sont conservés sept jours. Le contrôle vérifie la provenance et le SHA-256 avant extraction. Le [script de bureau](../Tests/bureau-portable.ps1) exige le profil Windows éphémère du runner GitHub.

1. Vérifier le marqueur portable et l’absence de fichier maître dans le ZIP extrait. Lancer `WAPTEXT.exe --verifier --outil Pack`. Le signal WebView2 est arrivé en 5 218 ms, lancement du processus compris. Cette sonde laisse le dossier sans fichier maître.
2. Ouvrir `Config/WAPTEXT-Config.exe`. Choisir **Fichiers** pour charger le CSV fictif sans identifiants puis le JSON de préproduction décrit ci-dessus. Le test ne renseigne aucun rattachement à la main.
3. Cliquer sur **Analyser la sélection**, puis utiliser **Exporter le ZIP** et **Créer WAPTEXT-Master.json** dans un dossier vide dont le chemin contient un espace. Vérifier les deux chemins affichés dans **Fichier relu et vérifié**, la présence des fichiers et celle du bouton **Ouvrir le dossier**. L’ouverture de l’Explorateur reste à contrôler manuellement.
4. Comparer les empreintes des deux JSON, celui du ZIP et celui enregistré seul. Elles sont identiques. Vérifier les trois fiches, la latitude 46,5 du site AA, le service 015 de BB, le rattachement de BB à AA et le service de préproduction 007. Les chemins d’annuaire et les sections brutes de la source doivent rester absents.
5. Ouvrir la console, choisir **Sombre** puis la fermer. Contrôler que le fichier maître apparaît au côté du programme sans export. Relancer la console et importer les deux sources dans **Configuration portable**. Attendre le code BB dans l’aperçu puis cliquer sur **Enregistrer dans ce dossier portable**. Vérifier les trois fiches, les services, les coordonnées, le rattachement et la conservation du thème.
6. Modifier la source comme indiqué ci-dessus. Reprendre le CSV et le fichier de codes dans WAPTEXT Config, puis dans la console. **Dans les deux cas, créer les copies JSON et ZIP avant d’enregistrer dans le dossier.** Vérifier les octets du maître de chaque paire, le lien BB → AA, le service 008 et les trois sites. Contrôler aussi le fichier de sites inclus dans chaque ZIP. L’empreinte du fichier actif doit rester inchangée après les exports.
7. Enregistrer directement dans la console. Vérifier le nouveau service et le rattachement, puis relancer, choisir **Clair** et fermer la console. Relire le thème et le lien sur disque. Avec `waptext-cli.exe --json --config`, contrôler le mode portable, les trois sites et la préproduction.

## Vérifications complémentaires

Sur un second PC sous Windows 11 x64, la console a identifié le siège depuis le CSV sans identifiants, puis a réimporté les deux fichiers sans saisie. Les copies JSON et ZIP ont gardé le rattachement et le nouveau service sans modifier le profil actif. Après enregistrement et réouverture, le lien et le service ont été relus. Les 16 recettes CLI ont réussi. Sur ce PC, le pilote du test de WAPTEXT Config a trouvé le bouton « Fichiers » et lui a donné le focus, mais il n’a pas détecté la boîte de sélection. Les deux exports de Config ont été validés sur le bureau Windows de GitHub.

| Environnement | Résultats |
| --- | --- |
| Windows x64, construction | 468 tests Rust réussis, tous programmes confondus. Contrôle de compilation de toutes les cibles. Cinq avertissements de fonctions inutilisées dans la bibliothèque de test. |
| Windows x64, adaptateurs | Sept tests Python des horaires, contrôle des cinq points d’entrée de l’adaptateur sur processus simulés, quatre aperçus horaires. Contrôle du marqueur neuf, des JSON v1 à v3, d’une archive antérieure et du refus sans repli. |
| Windows x64, interface | 42 suites JavaScript, dont les parcours Chromium hors ligne, l’enregistrement automatique, les quatre reçus d’export, les filtres par site et les transferts de sélection. Ces parcours utilisent des réponses simulées. |
| macOS | 387 tests de bibliothèque, 42 du préparateur et 42 suites JavaScript. Contrôle du préparateur dans Chromium, avec et sans fichier maître dans le dossier portable et révision du choix manuel. Six ordres de lecture pour deux formats de configuration. Pour chaque combinaison, comparaison des JSON, relecture par la CLI et contrôle du retrait de la configuration. Contrôle séparé de 32 combinaisons dans Config, quatre formats de lieux, deux formes de configuration, deux ordres et deux types de tags. |
| Archive | Vérification indépendante des 34 fichiers du ZIP. Trois exécutables, deux chargeurs WebView2 vérifiés, ressources, licences, marqueur, exemples, 16 recettes et trois rapports. Absence de configuration active et d’installateur. |

## Temps de calcul

Dans la CLI Windows, trois séries de 50 mesures après cinq échauffements sur 2 844 postes fictifs en mémoire. Les couples indiquent la médiane et le 95ᵉ percentile en microsecondes. Le réseau et le rendu de la fenêtre sont exclus. Les relevés complets se trouvent dans `Banc`.

| Opération | Série 1 | Série 2 | Série 3 |
| --- | ---: | ---: | ---: |
| Filtre cumulatif | 886,5 / 1 081 | 887 / 932 | 849,5 / 897 |
| Répartition des sites | 493 / 669 | 489 / 544 | 465,5 / 512 |
| Plan de vagues | 4 277,5 / 4 913 | 4 273,5 / 4 516 | 4 193,5 / 4 723 |

Les 16 recettes ont réussi et `selection.audit` a retrouvé 1 896 fiches prêtes. Le catalogue des commandes a été comparé au fichier de référence.

Sur macOS arm64, le [banc des vues](../Tests/bench-vues.js) a exécuté vingt cycles dans Chromium 159, sur 3 000 postes synthétiques, sans erreur. Les médianes et 95ᵉ percentiles sont de 32,7 et 37,2 ms pour le filtre, 40,2 et 45,9 ms pour la pagination, 33,3 et 34,2 ms pour l’ouverture de fiche. Ces mesures concernent le navigateur hors ligne avec un moteur simulé.

## Limites

Les tests utilisent des postes fictifs. Aucun accès au parc ni déploiement. La signature WAPT, la lecture de la file et des journaux sur un agent réel, le client installé dans un dossier personnalisé, les délégations d’annuaire et les effets d’une campagne restent à vérifier sur un banc adapté. Consulter la [matrice de parité](PARITE.md).

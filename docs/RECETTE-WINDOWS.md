# Recette Windows de WAPTEXT 3.5-9

Le 29 décembre 2026, [GitHub Actions sur Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52507754794) a construit le [code 8bbc8e4](https://github.com/M4D135/WAPTEXT/commit/8bbc8e4). Le [test sur le bureau Windows](https://github.com/M4D135/WAPTEXT/actions/runs/52510300104) réutilise le ZIP issu de cette compilation. La [recette 3.5-8](https://github.com/M4D135/WAPTEXT/blob/v3.5-8/docs/RECETTE-WINDOWS.md) reste disponible.

## Lecture des unités de sites

Les [tests du lecteur](../Rust/src/studio/locations/site_ous/tests.rs) simulent les réponses d’Active Directory. Ils couvrent les suffixes de 1 à 4 lettres, les codes déclarés, les motifs, les alias, les services et l’exclusion de la préproduction. Une réponse interrompue, trop volumineuse ou privée d’une branche écarte tous les résultats de la lecture. Deux codes concurrents de même priorité pour un lieu non codé doivent bloquer la fusion. Un tag exact sur une OU doit primer sur un motif plus général du lieu. La lecture reste désactivée pour une configuration de simulation, même quand les indicateurs sont des chaînes de caractères.

Dans le test de bureau ci-dessous, le domaine de la configuration et celui de la racine fictive sont volontairement différents. L’import doit rester possible avec les fichiers seuls, sans exporter les chemins d’annuaire. Cette recette ne valide pas la connexion LDAP sur un domaine réel.

Pour la recette sur un domaine de test autorisé, comparer le nombre d’enfants directs visibles avec le bilan des OU, puis vérifier **Codes des lieux**. Contrôler qu’une sous-unité ne fournit aucun code. Dans la console, basculer sur **Fichiers seuls** puis **Lire les OU du domaine** et comparer les résultats. Dans Config, effectuer les deux analyses avec et sans **Lire les OU de sites du domaine Windows**. Comparer les codes résolus du JSON et du ZIP.

## Codes des lieux et rattachement dès le premier import

Le premier CSV ne comporte aucun identifiant renseigné. La colonne `VilleId` contient le nom de la commune. Le lieu fictif Aalys porte les alias Campus et Siege. La configuration déclare BB et son service 007, sans parent codé. Le préfixe unique du siège donne AA. Vérifier le lien **BB → AA** sans renseigner de destination.

Le deuxième lieu s’appelle Atelier Ouest et possède l’alias Rivage Bleu. Dans la configuration, le motif `Rivage *` donne QZ. Ce code ne figure ni dans le nom ni dans l’alias. Son service est 024.

Le second CSV retire l’alias Siege. Le service de préproduction passe de 007 à 008 et celui de QZ passe de 024 à 026. Ces changements permettent de vérifier que la copie utilise les nouvelles sources et retrouve le rattachement déjà enregistré dans le dossier.

## Reproduire le test du ZIP

Dans **Actions → WAPTEXT Windows x64 DEV**, choisir la branche de développement. Lancer le workflow en laissant le champ `portable_run` vide. Après la construction, lancer le même workflow avec le numéro de cette exécution dans `portable_run`. Les artefacts sont conservés sept jours. Le contrôle vérifie la provenance et le SHA-256 avant extraction. Le [script de bureau](../Tests/bureau-portable.ps1) exige le profil Windows éphémère du runner GitHub.

1. Vérifier le marqueur portable et l’absence de fichier maître dans le ZIP extrait. Lancer `WAPTEXT.exe --verifier --outil Pack`. Le signal WebView2 est arrivé en 6 082 ms, lancement du processus compris. Cette sonde laisse le dossier sans fichier maître.
2. Ouvrir `Config/WAPTEXT-Config.exe`. Choisir **Fichiers** pour charger le CSV fictif sans identifiants puis le JSON de préproduction décrit ci-dessus. Le test ne renseigne aucun rattachement à la main.
3. Cliquer sur **Analyser la sélection**, puis utiliser **Exporter le ZIP** et **Créer WAPTEXT-Master.json** dans un dossier vide dont le chemin contient un espace. Vérifier les deux chemins affichés dans **Fichier relu et vérifié**, la présence des fichiers et celle du bouton **Ouvrir le dossier**. L’ouverture de l’Explorateur reste à contrôler manuellement.
4. Comparer les empreintes des deux JSON, celui du ZIP et celui enregistré seul. Elles sont identiques. Vérifier les trois fiches, la latitude 46,5 du site AA, le service 015 de BB, le rattachement de BB à AA et le service de préproduction 007. Le lieu QZ doit garder son alias, sa latitude 46,7 et le service 024. Le motif et les sections brutes de la configuration ne doivent pas apparaître dans les copies. Les chemins d’annuaire doivent rester absents.
5. Ouvrir la console, choisir **Sombre** puis la fermer. Contrôler que le fichier maître apparaît au côté du programme sans export. Relancer la console et importer les deux sources dans **Configuration portable**. Attendre le code BB dans l’aperçu puis cliquer sur **Enregistrer dans ce dossier portable**. Vérifier les trois fiches, les services, les coordonnées, le rattachement et la conservation du thème.
6. Modifier la source comme indiqué ci-dessus. Reprendre le CSV et le fichier de codes dans WAPTEXT Config, puis dans la console. **Dans les deux cas, créer les copies JSON et ZIP avant d’enregistrer dans le dossier.** Vérifier les octets du maître de chaque paire, le lien BB → AA, les services 008 et 026 et les trois sites. Contrôler aussi le fichier de sites inclus dans chaque ZIP. L’empreinte du fichier actif doit rester inchangée après les exports.
7. Enregistrer directement dans la console. Vérifier le nouveau service et le rattachement, puis relancer, choisir **Clair** et fermer la console. Relire le thème et le lien sur disque. Avec `waptext-cli.exe --json --config`, contrôler le mode portable, les trois sites et la préproduction.

## Vérifications complémentaires

Sur un second PC sous Windows 11 x64, la console a lu le code QZ sur l’alias du lieu et identifié le siège dès le premier import. Au réimport, les copies JSON et ZIP ont gardé le rattachement et les services actualisés avant l’enregistrement direct. La réouverture et la lecture sur disque ont confirmé le thème, le lien et le service 026 du lieu QZ. Les 16 recettes CLI ont réussi. Sur ce PC, le pilote de test a trouvé le bouton « Fichiers » de WAPTEXT Config sans détecter la boîte de sélection. Les deux exports du préparateur ont été validés sur le bureau Windows de GitHub.

| Environnement | Résultats |
| --- | --- |
| Windows x64, construction | 500 tests Rust réussis, tous programmes confondus. Contrôle de compilation de toutes les cibles. Cinq avertissements de fonctions inutilisées dans la bibliothèque de test. |
| Windows x64, adaptateurs | Sept tests Python des horaires, contrôle des cinq points d’entrée de l’adaptateur sur processus simulés, quatre aperçus horaires. Contrôle du marqueur neuf, des JSON v1 à v3, d’une archive antérieure et du refus sans repli. |
| Windows x64, interface | 42 suites JavaScript, dont les parcours Chromium hors ligne, l’enregistrement automatique, les quatre reçus d’export, les filtres par site et les transferts de sélection. Ces parcours utilisent des réponses simulées. |
| macOS | 403 tests de bibliothèque, 57 du préparateur et 42 suites JavaScript. Contrôle du préparateur dans Chromium, avec et sans fichier maître dans le dossier portable et révision du choix manuel. Six ordres de lecture pour deux formats de configuration. Pour chaque combinaison, comparaison des JSON, relecture par la CLI et contrôle du retrait de la configuration. Contrôle séparé de 32 combinaisons dans Config, quatre formats de lieux, deux formes de configuration, deux ordres et deux types de tags. Sur 150 lieux fictifs, les 16 parcours combinant lieux CSV ou JSON, deux ordres et quatre types de configuration ont retrouvé chaque code et chaque service dans les deux exports. |
| Archive | Vérification indépendante des 34 fichiers du ZIP. Trois exécutables, deux chargeurs WebView2 vérifiés, ressources, licences, marqueur, exemples, 16 recettes et trois rapports. Absence de configuration active et d’installateur. |

## Temps de calcul

Dans la CLI Windows, trois séries de 50 mesures après cinq échauffements sur 2 844 postes fictifs en mémoire. Les couples indiquent la médiane et le 95ᵉ percentile en microsecondes. Le réseau et le rendu de la fenêtre sont exclus. Les relevés complets se trouvent dans `Banc`.

| Opération | Série 1 | Série 2 | Série 3 |
| --- | ---: | ---: | ---: |
| Filtre cumulatif | 810 / 864 | 806 / 864 | 811,5 / 1 417 |
| Répartition des sites | 402 / 448 | 401 / 439 | 407 / 435 |
| Plan de vagues | 4 258 / 4 807 | 4 224,5 / 4 615 | 4 215,5 / 4 382 |

Les 16 recettes ont réussi et `selection.audit` a retrouvé 1 896 fiches prêtes. Le catalogue des commandes a été comparé au fichier de référence.

Sur macOS arm64, le [banc des vues](../Tests/bench-vues.js) a exécuté vingt cycles dans Chromium 159, sur 3 000 postes synthétiques, sans erreur. Les médianes et 95ᵉ percentiles sont de 29,2 et 31,5 ms pour le filtre, 33,3 et 34 ms pour la pagination, 33,2 et 33,4 ms pour l’ouverture de fiche. Ces mesures concernent le navigateur hors ligne avec un moteur simulé.

## Limites

Les tests utilisent des postes fictifs. Aucun accès au parc ni déploiement. La signature WAPT, la lecture de la file et des journaux sur un agent réel, le client installé dans un dossier personnalisé, les délégations d’annuaire et les effets d’une campagne restent à vérifier sur un banc adapté. Consulter la [matrice de parité](PARITE.md).

# Recette Windows de WAPTEXT 3.5-4

Le 29 décembre 2026, [GitHub Actions sur Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52474220828) a construit le [code 5316e17](https://github.com/M4D135/WAPTEXT/commit/5316e17). La [recette sur un bureau Windows](https://github.com/M4D135/WAPTEXT/actions/runs/52477760964) a testé la même archive, sans recompilation. Seuls le script de recette de bureau et la documentation ont changé après cette construction. Les mesures de la [version 3.5-3](https://github.com/M4D135/WAPTEXT/blob/eccefdb8f5e4438a6137bfcbe829bdd0f8a32f8a/docs/RECETTE-WINDOWS.md) restent disponibles.

## Comment reproduire le contrôle du ZIP

Dans **Actions → WAPTEXT Windows x64 DEV**, choisir la branche de développement. Lancer le workflow en laissant le champ `portable_run` vide. Une fois la construction réussie, lancer le même workflow sur cette branche avec le numéro de l’exécution dans `portable_run`. Les artefacts de CI sont conservés sept jours. Le contrôle vérifie la provenance et le SHA-256 avant extraction dans un nouveau dossier. Le [script de bureau](../Tests/bureau-portable.ps1) exige un profil Windows éphémère hébergé par GitHub.

1. Vérifier la présence du marqueur et l’absence de fichier maître dans le ZIP extrait. Lancer `WAPTEXT.exe --verifier --outil Pack`. Le signal de démarrage WebView2 est arrivé en 6 677 ms. Cette mesure isolée inclut le lancement du processus et ne prédit pas le temps de connexion à un serveur.
2. Ouvrir `Config/WAPTEXT-Config.exe`. Choisir **Fichiers**, sélectionner le CSV des exemples puis cliquer sur **Analyser la sélection**.
3. Avec **Exporter le ZIP** puis **Créer WAPTEXT-Master.json**, choisir deux noms de fichiers dans un dossier vide dont le chemin contient un espace. Vérifier pour chacun l’existence du fichier et le chemin affiché dans **Fichier relu et vérifié**.
4. Compter les deux fichiers, extraire le JSON du ZIP et comparer son SHA-256 à celui du JSON exporté seul. Les deux contenus sont identiques et contiennent les deux sites de l’exemple.
5. Ouvrir la console en mode graphique. Sélectionner **Sombre**. Contrôler que le fichier `WAPTEXT-Master.json` est créé dans le dossier du programme sans export. Fermer la console.
6. Ajouter un site fictif et son code rattaché à ce fichier. Rouvrir la console, choisir **Clair** et la fermer. Contrôler le nouveau thème et le rattachement dans le JSON. Vérifier la présence d’un site et le mode portable avec `waptext-cli.exe --json --config`.

Le scénario vérifie la présence de **Ouvrir le dossier**. L’ouverture effective dans l’Explorateur reste à contrôler sur un bureau interactif.

### Difficultés de la recette

Le menu de thème expose plusieurs actions d’accessibilité et s’est refermé pendant certains clics du pilote. Les premières tentatives n’ont pas confirmé l’écriture du thème. Le script attend désormais le formulaire portable avant de cliquer dans la WebView du processus de test et vérifie directement le JSON.

Pour Config, l’arbre d’accessibilité seul ne retrouvait pas le sélecteur. Le contrôle utilise les dialogues Win32 de l’application et de son processus WebView2, puis le nom proposé pour le fichier. Une tentative qui modifiait le texte sans simuler la saisie n’a pas retrouvé le fichier à la destination attendue. Le test remplace maintenant le texte sélectionné, attend la prise en compte du changement et vérifie le champ avant validation. Ce constat sur l’automatisation ne permet pas de déduire la cause d’un export introuvable sur une autre machine. Ces adaptations portent sur le pilote de test. L’application et l’archive sont restées identiques.

## Contrôles complémentaires

| Environnement | Résultats |
| --- | --- |
| Windows x64, construction | 422 tests Rust réussis, tous programmes confondus. Contrôle de compilation de toutes les cibles. Cinq avertissements de fonctions inutilisées dans la bibliothèque de test. |
| Windows x64, adaptateurs | Sept tests Python des horaires, contrôle des cinq points d’entrée de l’adaptateur sur processus simulés, quatre aperçus horaires. Contrôle du marqueur neuf, des JSON v1 à v3, d’une archive antérieure et du refus sans repli. |
| Windows x64, interface | 42 suites JavaScript, dont les parcours Chromium hors ligne, l’enregistrement automatique, les quatre reçus d’export, les filtres par site et les transferts de sélection. Ces parcours utilisent des réponses simulées. |
| macOS | 362 tests du moteur, 21 du préparateur et 42 suites JavaScript. Contrôle du préparateur dans Chromium. Six ordres de lecture pour deux formats de configuration. Pour chaque combinaison, comparaison des JSON, relecture par la CLI et contrôle du retrait de la configuration. |
| Archive | Vérification indépendante des 34 fichiers du ZIP. Trois exécutables, deux chargeurs WebView2 vérifiés, ressources, licences, marqueur, exemples, 16 recettes et trois rapports. Absence de configuration active et d’installateur. |

## Temps de calcul

Dans la CLI Windows, trois séries de 50 mesures après cinq échauffements sur 2 844 postes fictifs en mémoire. Les couples indiquent la médiane et le 95ᵉ percentile en microsecondes. Le réseau et le rendu de la fenêtre sont exclus. Les relevés complets se trouvent dans `Banc`.

| Opération | Série 1 | Série 2 | Série 3 |
| --- | ---: | ---: | ---: |
| Filtre cumulatif | 701,5 / 1 163 | 682 / 749 | 683,5 / 755 |
| Répartition des sites | 332 / 374 | 339,5 / 493 | 336,5 / 372 |
| Plan de vagues | 3 657 / 6 193 | 3 693 / 6 167 | 3 724 / 4 237 |

Les 16 recettes ont réussi et `selection.audit` a retrouvé 1 896 fiches prêtes. Le catalogue des commandes a été comparé au fichier de référence.

Sur macOS arm64, le [banc des vues](../Tests/bench-vues.js) a exécuté vingt cycles dans Chromium 159, sur 3 000 postes synthétiques, sans erreur. Les médianes et 95ᵉ percentiles sont de 22,9 et 29 ms pour le filtre, 30,9 et 39,4 ms pour la pagination, 33,3 et 34,2 ms pour l’ouverture de fiche. Ces mesures concernent le navigateur hors ligne avec un moteur simulé.

## Limites

Le PC de recette habituel était indisponible. Cette version a été testée sur les bureaux Windows de GitHub Actions. Aucun accès au parc ni déploiement. La signature WAPT, la lecture de la file et des journaux sur un agent réel, le client installé dans un dossier personnalisé, les délégations d’annuaire et les effets d’une campagne restent à vérifier sur un banc adapté. Consulter la [matrice de parité](PARITE.md).

# Recette Windows de WAPTEXT 3.5-3

Le 28 décembre 2026, [GitHub Actions sur Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52384024453) a construit le [code 4b113ed](https://github.com/M4D135/WAPTEXT/commit/4b113ed). Les compléments de documentation suivent la construction. Le [rapport de la version précédente](https://github.com/M4D135/WAPTEXT/blob/c442b3909e8f45e00a16dfc3ef03358c11070683/docs/RECETTE-WINDOWS.md) conserve les anciennes mesures.

## Parcours vérifié sur le bureau Windows

Le banc utilise Windows 11 x64 build 26300 et Edge 159. Les sources sont les fichiers fictifs du dossier [Exemples](../Atelier/Exemples). Les boîtes de dialogue ont été pilotées sur le processus de la console de recette.

1. Extraire les neuf fichiers de la distribution portable en local et lancer `WAPTEXT.exe --outil Pack`.
2. Cliquer sur **Importer** sous **Sites et communes**. Choisir `cartographie.csv` puis vérifier que le bouton permet de changer de fichier.
3. Importer `parametres.txt` dans **Codes et préproduction** et vérifier la présence de **Service 004** dans le tableau.
4. Cliquer sur **Exporter la configuration…** et choisir un dossier vide. Un seul fichier `WAPTEXT-Master.json` est créé.
5. Contrôler les deux lieux, la latitude 46,5 du site ZA, le service de préproduction 004 et le service 015 au catalogue. Le champ témoin exclu et les chemins d’annuaire sont absents.
6. Copier le JSON près de l’exécutable. Lancer `waptext-cli.exe --json --config` depuis un autre répertoire. La réponse confirme le mode portable, deux sites et une préproduction.

Ces six étapes ont réussi avec les binaires de la CI. Deux tentatives initiales de pilotage par l’interface d’accessibilité ont ouvert le sélecteur sans trouver la zone de saisie. Le contrôle final a utilisé les champs natifs de la boîte de dialogue du processus testé.

## Bilans par environnement

| Banc | Résultat |
| --- | --- |
| GitHub Actions Windows x64 | 407 tests Rust réussis, tous programmes confondus. Compilation de la console, de la CLI, du Setup, du gestionnaire, du préparateur et des horaires. Cinq avertissements de fonctions inutilisées dans la bibliothèque de test. |
| Même runner | Sept tests Python des horaires, contrôle des cinq points d’entrée de l’adaptateur, CLI portable JSON v1 à v3 et ZIP antérieur, 16 recettes CLI, quatre aperçus d’horaires et 40 suites JavaScript réussis. |
| PC Windows, version portable | Lecture depuis le dossier du programme malgré un répertoire courant différent. Avec le fichier du préparateur, passage de zéro à deux sites dont un en préproduction. Retour à zéro après retrait. Le test du fichier exporté par la console est détaillé ci-dessus. |
| PC Windows et runner, Setup | Deux installations par environnement. Contrôle du raccourci et de l’inscription, des neuf fichiers, du refus de conflit et de la migration de l’ancien lien. Retrait vérifié. |
| PC Windows, bureau interactif | Quatre démarrages de `WAPTEXT.exe --verifier --outil Pack` terminés avec le code 0 en 705, 6 203, 6 313 et 6 156 ms. Les relances espacées d’une seconde restent plus lentes. Cause non établie. La sonde mesure l’initialisation, sans interaction avec un serveur. |
| PC Windows, Edge et Playwright | 40 suites JavaScript réussies, dont la vérification statique du catalogue. Les parcours dans Edge utilisent la page assemblée et des réponses synthétiques du moteur. |
| macOS | 348 tests de bibliothèque, 20 du préparateur et quatre du Setup. Sept tests Python des horaires. Adaptateur contrôlé avec les fichiers du paquet construit. 40 suites JavaScript et parcours du préparateur sous Chrome. |
| Fusion et relecture locales | Trois sources fictives dans six ordres, avec configuration directe puis avec enveloppe au schéma 1. Dans les douze cas le JSON direct du préparateur est identique à celui du ZIP, puis relu par la CLI. Les deux ordres de la console sont aussi couverts en Rust. Acceptation de 250 sites, refus de 251, d’un deuxième site de préproduction, d’un code dupliqué et d’un alias ambigu. |

## Incident corrigé

Le [premier essai Windows](https://github.com/M4D135/WAPTEXT/actions/runs/52382292925) a échoué dès la création de l’installation de test. Le test de cycle a trouvé un dossier sans marqueur. Les tests de cycle et de conflit construisaient leur chemin avec le même libellé, le même processus et une horloge pouvant renvoyer le même instant. Le [correctif 2d20f45](https://github.com/M4D135/WAPTEXT/commit/2d20f45) ajoute un compteur. Un test impose 128 créations au même instant et exige 128 noms distincts. La vérification du marqueur reste en place. L’exécution intermédiaire a été remplacée par la construction finale pour inclure la vérification des deux exemples livrés et le guide corrigé dans l’archive du préparateur.

## Mesures de la CLI sur le PC

Trois séries de 50 mesures sur 2 844 postes fictifs en mémoire. Les valeurs sont des microsecondes. Les mesures excluent le réseau et le rendu de la fenêtre.

| Traitement | Médianes des trois séries | 95ᵉ centiles |
| --- | --- | --- |
| Filtre cumulatif | 746 / 852 / 747,5 | 939 / 1 146 / 943 |
| Répartition des sites | 287 / 286 / 284 | 371 / 368 / 301 |
| Plan de vagues | 5 356 / 5 733,5 / 5 425,5 | 5 849 / 6 305 / 5 875 |

Les 16 recettes ont réussi et `selection.audit` a retrouvé 1 896 fiches prêtes. Les trois mesures de la CI se trouvent dans le dossier Banc de l’archive complète.

## Distribution et limites

Les neuf fichiers portables correspondent octet pour octet au dossier de l’archive complète et aux fichiers du paquet technicien, et sont présents dans le Setup. Le ZIP du Setup contient son seul exécutable. Les deux paquets portent la maturité DEV. Aucune configuration privée n’est dans les fichiers de livraison.

Les tests ne couvrent pas les droits de comptes réels, la signature WAPT, la remontée des journaux depuis un parc réel, l’installation personnalisée sur le poste professionnel, le passage entre deux comptes de widgets ni le déploiement des paquets. Les réponses WAPT et annuaire sont simulées. Aucun déploiement sur un parc ni mise en domaine. Voir la [matrice de parité](PARITE.md).

## Contrôle après publication

Les huit fichiers de la [version 3.5-3](https://github.com/M4D135/WAPTEXT/releases/tag/v3.5-3) ont été téléchargés sans authentification. Leurs empreintes correspondent à celles des fichiers envoyés. Le tag pointe sur `2c9fa88`. Seuls des documents ont changé depuis le code testé par le workflow.

La console Windows relancée avec le JSON exporté a affiché son chargement depuis le dossier portable. Sur ce même bureau, la sélection de `parametres.txt` avant `cartographie.csv` puis un nouvel export dans un second dossier ont produit un JSON identique octet pour octet à celui du premier ordre. Les tâches temporaires, l’installation du Setup et le dossier de recette ont été retirés. Aucune action sur le parc.

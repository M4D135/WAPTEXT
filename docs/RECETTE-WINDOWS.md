# Recette Windows de WAPTEXT 3.5-2

Le code testé est [`968cb24`](https://github.com/M4D135/WAPTEXT/commit/968cb24). Les compléments de documentation suivent la construction. Le bilan de la [version précédente](https://github.com/M4D135/WAPTEXT/blob/v3.5-1/docs/RECETTE-WINDOWS.md) conserve les mesures de référence.

## Vérifications sous Windows

| Banc | Résultat |
| --- | --- |
| [GitHub Actions sur Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52338703089), Rust 1.90.0 MSVC | 389 tests Rust réussis, tous programmes confondus. Compilation de la console, de la CLI, du gestionnaire, du Setup, de Config et du moteur d’horaires. |
| Même runner | Sept tests Python des horaires, contrôle des cinq points d’entrée de l’adaptateur, 16 recettes CLI de démonstration et 40 suites JavaScript. Les échanges avec WAPT et AD sont simulés. |
| Setup sur profil éphémère | Deux installations réussies avec vérification des neuf fichiers, du registre et du raccourci. Refus du conflit avec un raccourci personnalisé, migration de l’ancien lien à l’octet près, puis retrait en conservant le lien personnalisé du test. |
| PC Windows 11 Pro x64, build 26300, Edge 159 et Node 22.20.0 | 40 suites JavaScript réussies avec Playwright 1.66.1, dont un contrôle statique du catalogue. Le navigateur a chargé la page assemblée et les réponses synthétiques du moteur Rust. |
| Même PC, Setup de distribution | Deux installations, migration du raccourci et refus du lien personnalisé contrôlés par le même script que la CI. Neuf fichiers conformes à chaque passage. Retrait vérifié. |
| Même PC, CLI et horaires | 16 recettes de démonstration réussies et trois séries de 50 appels de mesure. Le dimanche, la simulation horaire est inactive à 06 h 59, active à 07 h 00 et 08 h 59, inactive à 09 h 00. |
| Même PC, WebView2 sur le bureau interactif | Quatre démarrages avec le code de sortie zéro. La sonde de démarrage et le répertoire temporaire de recette ont été retirés. |

## Complément après publication

La connexion de recette a été rétablie après les tests Edge. Le PC a ensuite reçu les mêmes fichiers que la release `v3.5-2`, après vérification des empreintes. Ces essais complémentaires du 28 décembre 2026 n’ont entraîné aucune modification des fichiers publiés. Le rapport inclus dans le ZIP des sources correspond à l’état antérieur à cette dernière série de tests.

Sur le bureau du PC, la sonde `--verifier` a mesuré **2 491 ms, 6 110 ms, 5 849 ms et 5 863 ms** entre le lancement et la fin du processus, avec une seconde d’intervalle entre deux essais. Le démarrage inclut le signal Init de la WebView. Le tableau de bord connecté et le temps de réponse d’un serveur réel restent hors de cette mesure. Le délai des relances rapprochées mérite une investigation complémentaire. Les durées ci-dessous pour les calculs CLI proviennent exclusivement du runner. Les mesures brutes de la CLI du PC n’ont pas été rapatriées avant le nettoyage.

La compilation de la cible de tests indique cinq fonctions Windows inutilisées, liées au remplacement du client réel par les données de test. La cible de livraison utilise ces fonctions. Les trois séries du banc et le paquet horaire d’exemple ont été contrôlés sans installation du paquet.

## Mesures de la CLI sur le runner Windows

Le dossier Banc de l’archive complète contient trois séries distinctes sur 2 844 fiches fictives. Chaque série comporte 50 appels mesurés après échauffement. Les valeurs sont exprimées en microsecondes. Les médianes et le 48ᵉ rang de chaque série ont été recalculés à partir des données brutes.

| Opération | Médianes des trois séries | p95 des trois séries |
| --- | --- | --- |
| Filtre cumulatif | 687,0 / 686,5 / 674,5 | 773 / 783 / 716 |
| Répartition des sites | 336,5 / 334,0 / 342,0 | 369 / 371 / 438 |
| Plan de vagues | 3869,5 / 3957,5 / 4037,0 | 5594 / 4551 / 4870 |

Ces durées mesurent les calculs locaux. Elles excluent la connexion WAPT, l’attente de l’agent et le rendu de la page.

## Contrôles complémentaires

- Sur macOS, 336 tests de la bibliothèque Rust, 15 tests du préparateur et sept contrôles Python du paquet horaire réussis. Les tests qui refusent les liens de répertoire utilisent un dossier temporaire physique. Les tests d’affichage de la carte et de l’annuaire utilisent des noms, coordonnées de démonstration et identités fictives.
- Sur Chromium, les parcours ont contrôlé les 35 entrées, les sept commandes de configuration et la navigation au clavier en largeur compacte. Les tests de carte et de configuration ont couvert trois largeurs et deux thèmes. Les tests de lots ont exercé dix tailles de sélection et cinq largeurs.
- Sur le Mac, 20 cycles de navigation avec 3 000 postes simulés et zéro erreur. Les p95 mesurés atteignent 57,9 ms pour le filtre, 34 ms pour la fiche et 268,3 ms pour la réception du tableau. Les mesures reposent sur le pont de simulation de `Tests/bench-vues.js`.
- Les contrôles des archives couvrent les empreintes, le contenu des ZIP et des deux paquets, la correspondance des neuf fichiers du Setup et du paquet technicien, et l’égalité de la page assemblée testée et publiée après normalisation des fins de ligne.

## Reproduire sur données fictives

Dans une invite cmd ouverte dans le dossier Banc de l’archive complète, exécuter les commandes suivantes.

~~~text
waptext-cli.exe --demo selection.audit
waptext-cli.exe --demo --json --stdin < Recettes\15-vagues-multisites.wx
waptext-cli.exe --json --bench
..\WAPTEXT\WAPTEXT.exe --verifier
~~~

La dernière commande requiert un bureau interactif et WebView2 Evergreen. Pour reconstruire et rejouer les contrôles du dépôt, suivre [RECONSTRUCTION.txt](../RECONSTRUCTION.txt). Le test d’installation utilise un profil de recette libre. L’ouverture du sélecteur Windows et l’installation d’un pack privé avec des droits administrateur ne sont pas automatisées par la suite de navigateur.

## Limites

Le diagnostic du client personnalisé a été éprouvé avec des chemins et des fichiers fictifs. L’installation signalée en production n’a pas été inspectée. Sans serveur de recette WAPT ni domaine raccordé, l’authentification, les signatures, les journaux renvoyés par un agent réel, le LDAP délégué, les droits et les mutations restent à qualifier. Le retrait de dépendance reste simulé. Le paquet horaire n’a pas été installé comme service. Les programmes et les deux paquets sont non signés. Aucun déploiement sur un parc.

Voir la [matrice de parité](PARITE.md) pour les fonctions partielles et le travail de portage restant.

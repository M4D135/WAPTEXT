# Recette Windows du 28 décembre 2026

WAPTEXT 3.5-1, Windows x64, code de la console `d3d0d20` et construction `f3c7616` avec le test de connexion révisé. La release contient aussi la documentation de cette recette. Les paquets et le Setup sont non signés.

## Quelles parties ont tourné sous Windows ?

| Banc | Épreuve | Résultat et portée |
| --- | --- | --- |
| Runner Windows MSVC, Rust 1.90.0 | [Référence 3.4-1](https://github.com/M4D135/WAPTEXT/actions/runs/52318916203) | Construction et tests de référence réussis sur le runner |
| Runner Windows MSVC | [Fabrication 3.5-1](https://github.com/M4D135/WAPTEXT/actions/runs/52329591240) | 377 tests Rust réussis, dont 358 pour WAPTEXT, 13 pour Config et six pour les horaires. Sept tests Python des horaires, les cinq points d’entrée de l’adaptateur technicien, les 16 recettes, les 39 suites JavaScript et le cycle du Setup ont réussi. |
| PC Windows 11 Pro x64, build 26300 | CLI optimisée, trois séries par version et 16 scripts de démonstration | Les 16 recettes CLI ont réussi sur les deux versions. Les mesures de chaque série ont été relues et les médianes et p95 recalculés. |
| Même PC, Edge 159.0.4402.72, Node 22.20.0 et Playwright 1.66.1 | 39 suites JavaScript | 39 réussites, dont un contrôle statique. Pont simulé, page assemblée. Le test Actions modifié a été rejoué trois fois avec succès |
| Même PC, WebView2 Evergreen 159.0.4402.78 | Démarrage avec `WAPTEXT.exe --verifier` | Sur le bureau interactif, quatre codes zéro en 670, 6 147, 6 174 et 6 143 ms avec une seconde entre la fin d’un processus et la relance. Avec dix secondes d’intervalle, quatre autres démarrages ont réussi en 696, 936, 927 et 805 ms. En session distante sans bureau, la sonde a renvoyé le code 3 et le diagnostic WebView2 0x80070578, sans dialogue bloquant. |
| Même PC | Installation personnelle et retrait | Installation puis réinstallation du Setup personnel réussies. Les neuf empreintes, le raccourci et l’inscription ont été vérifiés à chaque passage. Retrait contrôlé. |
| Même PC | WAPTEXT Config 1.1 | Sur le binaire Config livré, ouverture sous WebView2 et réponse du moteur à la commande d’effacement vérifiées. Le sélecteur de fichiers de la construction intermédiaire 7c72983, de mêmes sources Config, n’a pas été détecté par le test automatisé. Import et enregistrement Win32 de bout en bout à confirmer. |
| Même PC | Horaires 1.1-1 | Les aperçus du dimanche à 06 h 59, 07 h 00, 08 h 59 et 09 h 00 donnent respectivement inactif, actif, actif et inactif. Aucune tâche horaire installée. |

Le runner compile les programmes. Les deux ZIP de la console sont reconditionnés pour la release. Le fichier Setup perd son suffixe de fabrication DEV. Tous les contenus décompressés, y compris le Setup lui-même, sont comparés octet par octet aux fichiers de la CI. La maturité DEV des deux paquets WAPT est indépendante du statut de la release GitHub. Les essais du PC utilisent les exécutables optimisés téléchargés après vérification des empreintes. Le banc ne contient aucun raccordement de recette WAPT autorisé pour ces essais. Aucun paquet WAPT installé, aucune authentification d’entreprise, aucune action sur l’annuaire, les services, les postes du parc ou le serveur. La sonde native s’arrête au message Init de la page locale. Elle ne mesure ni la fin du chargement d’un tableau ni une connexion WAPT.

## Temps de calcul de la CLI

Les deux versions utilisent 2 844 postes fictifs en mémoire. Chaque colonne contient les trois séries, dans leur ordre d’exécution. Temps en microsecondes. Chaque série comprend cinq échauffements puis 50 appels vérifiés par scénario. Le p95 utilise la 48ᵉ valeur triée. Les JSON inclus dans le ZIP complet correspondent au runner GitHub. Les mesures de ce tableau proviennent du PC distinct.

| Version | Scénario | Médianes (µs) | p95 (µs) |
| --- | --- | --- | --- |
| 3.4-1 | Filtre cumulatif | 603 / 616 / 566,5 | 813 / 817 / 591 |
| 3.4-1 | Répartition des sites | 261 / 260 / 277,5 | 287 / 292 / 286 |
| 3.4-1 | Plan de vagues | 5 164,5 / 5 362 / 4 982 | 6 311 / 6 762 / 5 924 |
| 3.5-1 | Filtre cumulatif | 760 / 1 169,5 / 1 168,5 | 1 013 / 1 294 / 1 413 |
| 3.5-1 | Répartition des sites | 285 / 629,5 / 469,5 | 295 / 767 / 625 |
| 3.5-1 | Plan de vagues | 5 435,5 / 7 622,5 / 6 691 | 6 240 / 8 708 / 7 963 |

### Contre-épreuve sur le même PC

Les deux versions ont d’abord été exécutées à des moments différents. La 3.5-1 a donné des p95 plus élevés sur ces séries. Pour limiter l’effet de la charge variable, les essais suivants alternent les versions, référence puis candidate aux séries 1 et 3, ordre inverse à la série 2. Les séries initiales restent visibles.

| Version | Scénario | Médianes (µs) | p95 (µs) |
| --- | --- | --- | --- |
| 3.4-1 | Filtre cumulatif | 558 / 579,5 / 575 | 596 / 751 / 596 |
| 3.4-1 | Répartition des sites | 264,5 / 280 / 286 | 277 / 440 / 321 |
| 3.4-1 | Plan de vagues | 9 913 / 5 002,5 / 5 159 | 12 480 / 5 528 / 6 263 |
| 3.5-1 | Filtre cumulatif | 1 749 / 588 / 568,5 | 1 960 / 600 / 594 |
| 3.5-1 | Répartition des sites | 1 053,5 / 264 / 278 | 1 396 / 277 / 315 |
| 3.5-1 | Plan de vagues | 3 964,5 / 3 103,5 / 2 947,5 | 8 357 / 4 900 / 3 446 |

La médiane des trois p95 de planification passe de 6 263 à 4 900 µs dans cette contre-épreuve. Pour le filtre, elle passe de 596 à 600 µs. Les écarts entre séries ne permettent pas de conclure à un gain systématique.

## Réactivité des écrans sur le PC

`Tests/bench-vues.js` utilise le navigateur Edge sans fenêtre avec 3 000 postes synthétiques à 1 460 × 910. Après une connexion initiale, chaque cycle filtre 100 résultats, avance d’une page de 50 lignes, ouvre la fiche, réinitialise le filtre, sélectionne tout, prépare 61 étapes incluant un pilote de cinq, abandonne, se déconnecte et se reconnecte avec de nouveaux identifiants. Le navigateur attend deux images consécutives conformes. Les p50 et p95 correspondent aux rangs 10 et 19 sur 20. Le pont, les données et le calcul des vagues sont simulés. Les temps de rendu et les calculs de la CLI sont mesurés séparément.

| Interaction | p50 (ms) | p95 (ms) | Objectif provisoire au p95 |
| --- | ---: | ---: | --- |
| Filtre | 56,5 | 61,7 | moins de 150 ms |
| Changement de page | 61,2 | 67,7 | moins de 100 ms |
| Ouverture de la fiche | 52,7 | 60,0 | à définir |
| Simulation et affichage des vagues | 36,4 | 46,5 | moins de 500 ms |
| Abandon des vagues | 32,5 | 39,7 | à définir |
| Déconnexion | 97,5 | 117,2 | à définir |
| Reconnexion avec réponse fictive | 241,2 | 303,5 | à définir |
| Réception → tableau stabilisé | 232,0 | 291,5 | à définir |

Les 20 cycles se sont terminés sans erreur. Les compteurs donnent une initialisation, 21 connexions dont l’initiale, 20 demandes de vagues et 20 déconnexions. Une seule page, 11 232 nœuds DOM et 1 410 écouteurs après chaque cycle. La mémoire JavaScript après collecte passe de 14 348 252 à 15 026 476 octets entre les cycles 1 et 20. Cette observation est trop courte pour écarter une fuite lente. La mémoire totale des processus WebView2 reste à mesurer.

## Anomalies rencontrées

- Sur le premier transfert de la référence vers le PC, 28 suites réussies, trois non lancées faute du fichier généré des vues et deux échecs. Le transfert incomplet omettait le module de rapprochement. L’autre défaut, la perte d’ouverture dans l’inventaire lors de la saisie, a été corrigé dans la console. L’assemblage complet et les données de test générées sont utilisés pour la 3.5-1.
- Le [premier essai MSVC](https://github.com/M4D135/WAPTEXT/actions/runs/52322021131) a révélé une soustraction invalide sur l’horloge monotone d’une machine récemment démarrée. Le contrôle utilise une échéance. Le [second essai](https://github.com/M4D135/WAPTEXT/actions/runs/52324256233) a réussi.
- Sur [l’essai avant livraison](https://github.com/M4D135/WAPTEXT/actions/runs/52327314092), les binaires et le Setup ont passé leurs contrôles. Un clic sur la connexion a dépassé cinq secondes dans Chromium. Le test attend désormais le dialogue puis les 2 843 fiches, dans une limite de trente secondes par attente initiale. Il vérifie qu’une seule connexion est demandée. Aucun clic de relance.
- Sur le bureau non interactif de la session distante, la sonde 3.4-1 ne s’est pas terminée dans le délai. Sur le bureau interactif, elle a renvoyé quatre codes zéro en 706, 6 024, 6 032 et 6 118 ms lors de relances espacées d’une seconde après la sortie. La version 3.5-1 renvoie désormais un code d’erreur sans ouvrir de boîte de dialogue en mode vérification.

## Rejouer

Dans une invite cmd depuis le dossier Banc de la distribution complète, utiliser de nouveaux fichiers pour conserver les résultats.

~~~text
waptext-cli.exe --demo selection.audit
waptext-cli.exe --demo --json --stdin < Recettes\15-vagues-multisites.wx
waptext-cli.exe --json --bench
..\WAPTEXT\WAPTEXT.exe --verifier
~~~

Après [reconstruction](../RECONSTRUCTION.txt), depuis le dépôt avec Playwright disponible et CHROME pointant vers un navigateur Chromium local, lancer les contrôles suivants.

~~~text
node Tests\test-actions.js
node Tests\test-lots-vues.js
node Tests\test-campagne.js
node Tests\test-suivi.js
node Tests\test-assistant.js
node Tests\bench-vues.js
~~~

Le workflow manuel comprend la recette du Setup sur un profil Windows jetable. Le script `Tests/installation-personnelle.ps1` refuse de commencer si une installation individuelle est détectée ou si la console est ouverte. Les essais d’intégration sur un serveur, les signatures et le cycle de vie des paquets gérés nécessitent une recette isolée séparée. Voir [la matrice de parité](PARITE.md).

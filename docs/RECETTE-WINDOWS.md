# Recette Windows de WAPTEXT 3.5-34

Le 1er janvier 2027, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/53141033674) du [code ad979c5](https://github.com/M4D135/WAPTEXT/commit/ad979c55ab7f50bd037050b0e57a41ae99d046c5) a validé **1 776 tests Rust, 159 suites JavaScript et 7 tests Python**. Le ZIP a ensuite été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/53145005754). Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

Archive portable `WAPTEXT-3.5-34-Portable-x64.zip` de 10 319 602 octets. L’empreinte SHA-256 est `17ea7915162928af805f4f2facd65bb1b3cace99703a021cecbcdd3bfe06d40b`. Le contrôle du contenu porte sur 57 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt.

## Contrôles de cette version

Le [tableau de reprise](REPRISE.md#vérifier-la-35-34) précise les vérifications à reprendre. Le [guide de configuration](CONFIGURATION.md) décrit les commandes et leurs limites.

| Ajout de la 3.5-34 | Contrôles sur données fictives |
| --- | --- |
| Cartes du serveur | Valeur absente, refus, route inconnue, résultat ancien, arrêt de la série et nouvelle tentative. |
| Droits déclarés | Droit modifié, relecture refusée, conservation de la date, changement de compte et filtre du répertoire. |
| Comptes et rôles | Rôle expiré ou non reconnu, refus du retrait du dernier administrateur nominatif sans date d’expiration, absence d’écriture en 2.7. |
| Deuxième fenêtre | Activation explicite, une seule vue détachée, fiche suivie par identifiant, absence de seconde lecture, fermeture au masquage ou à la déconnexion. |
| Copies d’annuaire | Choix désactivé au départ, droits, homonymes, changement réel et copies historiques sans responsable. |

## Bureau Windows hébergé

Le bureau hébergé a repris le ZIP de la compilation indiquée, après contrôle de sa provenance et de son empreinte. Il a ouvert la console et l’atelier, enregistré les thèmes, importé les lieux et les codes, exporté le JSON et le ZIP privé, relu la configuration après réouverture et créé un tableau de supervision en démonstration. Le premier affichage WebView2 a pris 6 336 ms, sur un seul démarrage.

La validation native sur plusieurs écrans Windows reste à effectuer. L’idée 165 reste bloquée sans recette sur un vrai serveur WAPT 2.7 de test. Les essais fictifs ne valident ni la modification des droits ni les écritures WADS sur cette version.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes sur les trois passages intégrés au ZIP. Les percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms |
| --- | ---: |
| Filtre cumulatif | 0,593 à 0,831 |
| Répartition des sites | 0,269 à 0,452 |
| Plan de vagues | 3,222 à 3,865 |

Sur le Mac, Les 1 725 tests Rust et les 67 essais du préparateur ont réussi. Les 159 suites JavaScript sont passées au premier essai. Les 26 commandes de la console ont été comparées. Le navigateur a exercé 27 scénarios du parc et 32 scénarios de l’annuaire sur données fictives. Les droits déclarés restent indicatifs. Le serveur décide de chaque demande. La deuxième fenêtre réutilise les données déjà lues et ne permet ni action ni confirmation. La collecte du responsable est facultative et respecte le périmètre de lecture.

Aucun domaine réel ni parc de production n’a été sollicité. Les droits, la réplication, les délégations et un vrai serveur WAPT restent à qualifier sur un banc isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-33

Le 1er janvier 2027, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/53134855898) du [code 5201f18](https://github.com/M4D135/WAPTEXT/commit/5201f180e7632a28770d383705bddd542dd1f909) a validé **1 752 tests Rust, 156 suites JavaScript et 7 tests Python**. Le ZIP a ensuite été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/53139177671). Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

Archive portable `WAPTEXT-3.5-33-Portable-x64.zip` de 10 186 711 octets. L’empreinte SHA-256 est `8019b463b1160e997d5147730273ced978612faa9923ca9f1017003a5ff43825`. Le contrôle du contenu porte sur 57 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt.

## Contrôles de cette version

Le [tableau de reprise](REPRISE.md#vérifier-la-35-33) précise les vérifications à reprendre. Le [guide de configuration](CONFIGURATION.md) décrit les commandes et leurs limites.

| Ajout de la 3.5-33 | Contrôles sur données fictives |
| --- | --- |
| Installation et réglages | Diagnostic incomplet, lecture des certificats, changements en attente, annulation et vérification des fonctions liées. |
| Seuils et comptes | Effectifs avant et après, référence absente, choix du profil par usage et changement de compte pendant un aperçu. |
| Sites et codes | Ligne invalide, doublons, conservation des rattachements, import annulé, copie impossible et retour en arrière. |
| Données locales | Aperçu par catégorie, modification pendant la confirmation et protection des reçus incertains. |
| Aide | Concordance de la version, liste des fichiers du ZIP, refus des scripts et des liens hors du dossier. |
| Démonstration | Refus des commandes réelles, absence d’appel HTTP ou LDAP, sélection inadmissible, quatre chiffres, annulation, relecture et fermeture. |

## Bureau Windows hébergé

Le bureau hébergé a repris le ZIP de la compilation indiquée, après contrôle de sa provenance et de son empreinte. Il a ouvert la console et l’atelier, enregistré les thèmes, importé les lieux et les codes, exporté le JSON et le ZIP privé, relu la configuration après réouverture et créé un tableau de supervision en démonstration. Le premier affichage WebView2 a pris 13 283 ms, sur un seul démarrage.

Les données du parc et de l’annuaire sont fictives. Sur Windows, contrôler l’ouverture des guides dans le navigateur par défaut, le dépôt de fichier hors de la zone et le retour à une copie du fichier maître dans un dossier de recette.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes sur les trois passages intégrés au ZIP. Les percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms |
| --- | ---: |
| Filtre cumulatif | 0,732 à 0,752 |
| Répartition des sites | 0,379 à 0,397 |
| Plan de vagues | 4,378 à 5,434 |

Sur le Mac, Les 1 699 tests Rust, les 67 essais du préparateur et les 156 suites JavaScript ont réussi. Les 26 commandes de la console ont été comparées. Les 32 scénarios de l’annuaire utilisent des données fictives. Le retour aux réglages a été vérifié avant et après le chargement du contenu, y compris en cas d’intervention au clavier. La démonstration s’ouvre après fermeture de la session et refuse les commandes du parc réel. Les seules modifications simulées concernent la mise à jour d’un lot et un téléphone fictif.

Aucun domaine réel ni parc de production n’a été sollicité. Les droits, la réplication, les délégations et un vrai serveur WAPT restent à qualifier sur un banc isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-32

Le 1er janvier 2027, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/53125419038) du [code 50ee86c](https://github.com/M4D135/WAPTEXT/commit/50ee86ce2da94d6b339d0dd36f970b5c98be90ba) a validé **1 693 tests Rust, 150 suites JavaScript et 7 tests Python**. Le ZIP a ensuite été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/53130280510). Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

Archive portable `WAPTEXT-3.5-32-Portable-x64.zip` de 9 712 775 octets. L’empreinte SHA-256 est `52f65d4137c3c412e37967b27c60bfa5d70659f6421dabb449228f8a5d94f7cc`. Le contrôle du contenu porte sur 34 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt.

## Contrôles de cette version

Le [tableau de reprise](REPRISE.md#vérifier-la-35-32) associe chaque comportement à ses tests. Le guide [Suivre le parc et préparer une réunion](SUIVRE-ET-PRESENTER.md) décrit les parcours du technicien.

| Ajout de la 3.5-32 | Vérifications sur données simulées |
| --- | --- |
| Résumés et changements | Conservation facultative, deux dates, notes et repères, relevé partiel, périmètre modifié, effacement et changement de compte. |
| Seuils et sites | Franchissement unique, retour sous le seuil, lecture inconnue, ouverture des postes sans sélection et refus d’une carte désactivée. |
| Modèles et conformité | Nouveaux widgets au format 2, paquet attendu, lecture incomplète et sélection de correctifs bloquée quand la fonction est coupée. |
| Réunion | Lecture refusée, nouvel essai, étape sautée et référence de la semaine précédente. |
| Présentation et fichiers | Pages vides, petits effectifs, notes, carte, version anonyme, annulation du choix de fichier et retour à un tableau antérieur. |

## Bureau Windows hébergé

Le bureau hébergé a repris le ZIP de la compilation indiquée, après contrôle de sa provenance et de son empreinte. Il a ouvert la console et l’atelier, enregistré les thèmes, importé les lieux et les codes, exporté le JSON et le ZIP privé, relu la configuration après réouverture et créé un tableau de supervision en démonstration. Le premier affichage WebView2 a pris 5 260 ms, sur un seul démarrage.

Les données de parc et d’annuaire sont fictives. Les nouveautés bureautiques restent à vérifier dans les applications des destinataires.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes sur les trois passages intégrés au ZIP. Les percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms |
| --- | ---: |
| Filtre cumulatif | 0,930 à 1,500 |
| Répartition des sites | 0,565 à 0,814 |
| Plan de vagues | 5,187 à 7,614 |

Sur le Mac, 1 645 tests Rust et 67 essais du préparateur ont réussi sur les données de test. Sur 150 suites JavaScript, 149 ont réussi au premier passage. La suite de recherche a dépassé son délai sous charge puis a réussi trois fois isolément, sans changement du seuil. Les 26 commandes de la console ont été comparées. Les tests ciblent aussi les fonctions désactivées, le changement de relevé et le refus des compositions enrichies sans numéro de format.

Aucun domaine réel ni parc de production n’a été sollicité. Les droits, la réplication, les délégations et un vrai serveur WAPT restent à qualifier sur un banc isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-31

Le 1er janvier 2027, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/53118438546) du [code 275bcc4](https://github.com/M4D135/WAPTEXT/commit/275bcc49232fdb419090d949e4919dd66a95fa2c) a validé **1 657 tests Rust, 146 suites JavaScript et 7 tests Python**. Le ZIP a ensuite été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/53122278238). Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

Archive portable `WAPTEXT-3.5-31-Portable-x64.zip` de 9 518 082 octets. L’empreinte SHA-256 est `ddd6bccb36652880415bb3b9f30e4bed83c9dfaf8d00b17683d23cf53c6010b1`. Le contrôle du contenu porte sur 34 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt. Le flux Windows vérifie le manifeste avant de créer le ZIP. Les deux fichiers distribués permettent de vérifier l’empreinte de l’archive, sans fournir ce manifeste séparément.

## Contrôles de cette version

Voir le [tableau de reprise](REPRISE.md#vérifier-la-35-31) et le [guide](ANNUAIRE-AU-QUOTIDIEN.md).

| Point à contrôler | Essais à rejouer |
| --- | --- |
| La création reprend le bon identifiant, refuse un homonyme remplacé et laisse le compte désactivé. L’annulation et une réponse perdue ne produisent aucun second envoi. | `directory::banc::recette::arrivee`, scénario `arrivee` de `test-recette-ad.js` |
| Un départ indique les données non lues. La réactivation du compte ou le remplacement du groupe empêche la préparation. | `domenia::departure`, `directory::banc::recette::depart`, scénario `depart` |
| Une comparaison relit les groupes choisis. Un lien ignoré ne réapparaît pas si l’écart a disparu. | `directory::banc::recette::alignement`, scénario `aligner` |
| Une sélection relit les GUID et signale les lignes ambiguës, trop longues ou au-delà de la limite. | `test-liste-collee.js`, `directory::banc::recette::liste`, scénario `liste` |
| Une action inverse vérifie la révision. La restauration vise un seul objet et la lecture d’une clé ne la garde pas. | `directory::banc::recette`, modules `inverse`, `corbeille`, `secrets` |

Vérifier aussi les 63 lignes d’autorisations, la lecture seule, les fonctions coupées entre deux étapes, les trois volets au clavier et les listes étroites. Les essais simulés ne qualifient ni les délégations d’un domaine, ni la réplication, ni l’effacement effectif du presse-papiers Windows.

## Bureau Windows hébergé

Le bureau hébergé a repris le ZIP de la compilation indiquée, après contrôle de sa provenance et de son empreinte. Il a ouvert la console et l’atelier, enregistré les thèmes, importé les lieux et les codes, exporté le JSON et le ZIP privé, relu la configuration après réouverture et créé un tableau de supervision en démonstration. Le premier affichage WebView2 a pris 6 358 ms, sur un seul démarrage.

Huit contrôles supplémentaires ont réussi sur la machine Windows éphémère. Des opérations réservées aux postes distants ont été refusées. Les vérifications de sessions, de relation de confiance et d’administrateurs ont signalé un écart d’identité. Le cache et les journaux locaux de WAPT étaient absents. Ces refus ne valident pas les fonctions distantes. La compilation signale du code inutilisé et des noms de constantes. Le flux de construction signale aussi des actions à mettre à jour pour Node.js.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes sur les trois passages intégrés au ZIP. Les percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms |
| --- | ---: |
| Filtre cumulatif | 0,762 à 0,764 |
| Répartition des sites | 0,382 à 0,407 |
| Plan de vagues | 4,925 à 5,578 |

Sur le Mac, 1 608 tests Rust, les 146 suites JavaScript et les 67 essais du préparateur ont réussi sur les données de test. Les 26 commandes de la console ont été comparées. La recette distingue le refus, l’annulation et la réponse perdue. Un compte est créé désactivé. Chaque lien se confirme séparément.

Aucun domaine réel ni parc de production n’a été sollicité. Les droits, la réplication, les délégations et un vrai serveur WAPT restent à qualifier sur un banc isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-30

Le 31 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/53033110691) du [code 3d6135d](https://github.com/M4D135/WAPTEXT/commit/3d6135d0a99557c0322b41aad7ba358a3191cb66) a validé **1 516 tests Rust, 146 suites JavaScript et 7 tests Python**. Le ZIP a ensuite été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/53037263615). Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

Archive portable `WAPTEXT-3.5-30-Portable-x64.zip` de 8 990 097 octets. L’empreinte SHA-256 est `e3a1010ec9a653292ef58f02717b8c0204ed60e2fa15070cceb737a47b9f3b40`. Le contrôle du contenu porte sur 34 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt.

## Contrôles de cette version

Le [tableau de reprise](REPRISE.md#vérifier-la-35-30) donne chaque comportement à conserver et son test. Le guide [Déployer sans surprise](DEPLOYER.md) décrit ce que voit le technicien.

| Ajout de la 3.5-30 | Vérifications sur données simulées |
| --- | --- |
| Contrôle avant l’envoi | Dépôt changé entre l’aperçu et la confirmation, client absent, dépendance introuvable, relevé périmé. |
| Sélection et vagues | Parc vide, un poste, cinq et 1 896 postes aux sites déséquilibrés, poste mis de côté, retrait annulé. |
| Campagne gardée | Fermeture en cours d’étape, poste renommé, version changée, réponse perdue, audit absent, plage horaire passant minuit. |
| Paquet et dépôt | Lecture incomplète, dépendances en boucle, signataire inconnu, paquet dont un autre dépend, vingt postes au plus. |
| Échecs et file | Journal manquant, réponse coupée, file gelée, numéro de tâche réattribué, annulation incertaine. |
| Écran Déploiement | Onglet coupé, réponse d’envoi perdue, glisser abandonné, 600 pixels de large, compteurs inconnus. |

## Bureau Windows hébergé

Le bureau hébergé a repris le ZIP de la compilation indiquée, après contrôle de sa provenance et de son empreinte. Il a ouvert la console et l’atelier, enregistré les thèmes, importé les lieux et les codes, exporté le JSON et le ZIP privé, relu la configuration après réouverture et créé un tableau de supervision en démonstration. Le premier affichage WebView2 a pris 6 427 ms, sur un seul démarrage.

Le PC de recette hors domaine n’était pas joignable pendant cette livraison. Aucun passage n’y a eu lieu.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes sur les trois passages intégrés au ZIP. Les percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms |
| --- | ---: |
| Filtre cumulatif | 0,765 à 1,233 |
| Répartition des sites | 0,392 à 0,403 |
| Plan de vagues | 4,325 à 4,701 |

Sur le Mac, 1 465 tests de bibliothèque Rust, 146 suites JavaScript, 67 tests du préparateur, huit tests du vérificateur et dix scénarios Chromium ont réussi. Dix-neuf erreurs ont été posées dans le contrôle avant l’envoi et dans les campagnes pour éprouver les essais. Une avait d’abord échappé, sur le relevé gardé avec un poste mis de côté : un essai ajouté la détecte.

Aucun domaine réel ni parc de production n’a été sollicité. Les droits, la réplication, les délégations et un vrai serveur WAPT restent à qualifier sur un banc isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-29

Le 31 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/53010701768) du [code a0c9730](https://github.com/M4D135/WAPTEXT/commit/a0c97307b94318ea2c966c2f3ad8f1119814ff32) a validé **1 468 tests Rust, 142 suites JavaScript et 7 tests Python**. Le ZIP a ensuite été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/53014176312). Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

Archive portable `WAPTEXT-3.5-29-Portable-x64.zip` de 8 518 504 octets. L’empreinte SHA-256 est `19626fd6543e4084903289534205d95c33694abfda734c763c792a94ad8765c4`. Le contrôle du contenu porte sur 34 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt.

## Contrôles de cette version

Le [tableau de reprise](REPRISE.md#vérifier-la-35-29) donne chaque comportement à conserver et son test. Le guide [Connaître le parc](CONNAITRE-LE-PARC.md) décrit ce que voit le technicien.

| Ajout de la 3.5-29 | Vérifications sur données simulées |
| --- | --- |
| Relevé étendu | Serveur fictif, colonnes refusées, date d’usine, lecture ratée ou annulée, identité partagée, 10 000 postes. |
| Logiciels et correctifs | Réponse coupée, nom sans correspondance, version illisible, module Windows Update refusé. |
| Écarts avec l’annuaire | Lecture limitée, unité seule, autre domaine, noms partagés, droits insuffisants, lecture seule. |
| Comparaison et doublons | Liste partielle, numéro générique, adresse masquée, quatre fiches au même UUID. |
| Dossier de sortie et garanties | Donnée refusée, fichier CSV avec une ligne fausse, autre compte, effacement confirmé. |
| Tableau commun | Tri, filtres cumulés, clavier, copie des lignes cochées, relecture sans perte du tri, 5 000 lignes. |

## Bureau Windows hébergé

Le bureau hébergé a repris le ZIP de la compilation indiquée, après contrôle de sa provenance et de son empreinte. Il a ouvert la console et l’atelier, enregistré les thèmes, importé les lieux et les codes, exporté le JSON et le ZIP privé, relu la configuration après réouverture et créé un tableau de supervision en démonstration. Le premier affichage WebView2 a pris 5 941 ms, sur un seul démarrage.

Le PC de recette hors domaine n’était pas joignable pendant cette livraison. Aucun passage n’y a eu lieu.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes sur les trois passages intégrés au ZIP. Les percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms |
| --- | ---: |
| Filtre cumulatif | 0,537 à 0,542 |
| Répartition des sites | 0,276 à 0,289 |
| Plan de vagues | 2,724 à 3,302 |

Sur le Mac, 1 414 tests de bibliothèque Rust, 142 suites JavaScript, 67 tests du préparateur, huit tests du vérificateur et dix scénarios Chromium ont réussi. Quarante-trois erreurs ont été posées dans le code pour éprouver les essais. Six avaient d’abord échappé : les essais ont été complétés et les détectent. Une dernière, sur les lignes hors filtre d’un tableau, n’a pas été rejouée seule après l’ajout de son essai.

Aucun domaine réel ni parc de production n’a été sollicité. Les droits, la réplication, les délégations et un vrai serveur WAPT restent à qualifier sur un banc isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-28

Le 31 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52998662520) du [code 3ce73e2](https://github.com/M4D135/WAPTEXT/commit/3ce73e2a6edf1fbfa8eed9b2a487998f1209104a) a validé **1 448 tests Rust, 133 suites JavaScript et 7 tests Python**. Le ZIP a ensuite été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/53003837625). Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

Archive portable `WAPTEXT-3.5-28-Portable-x64.zip` de 8 290 585 octets. L’empreinte SHA-256 est `4b21dc3fa7fb075cb93fb6c44b172a5887bcb80e46bdf6b3ce34a7e363c8d708`. Le contrôle du contenu porte sur 34 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt.

## Contrôles de cette version

Le [tableau de reprise](REPRISE.md#vérifier-la-35-28) donne chaque comportement à conserver et son test. Le guide [Agir sur un poste](AGIR-SUR-LE-POSTE.md) décrit ce que voit le technicien.

| Ajout de la 3.5-28 | Vérifications sur données simulées |
| --- | --- |
| Lectures d’un poste | Réponse refusée, partielle ou absente, changement de poste pendant l’attente, session WAPT fermée en route. |
| Services et sessions | État changé depuis la lecture, service hors liste, session sans heure d’ouverture, réponse perdue après l’envoi. |
| Redémarrage annoncé | Compte à rebours, annulation, code inattendu, poste qui ne revient pas, deux annonces à la fois. |
| Série sur plusieurs postes | Arrêt au premier échec, postes masqués par un filtre, relevé périmé, liste des postes non touchés. |
| Historique du poste | Ligne sans date, source illisible, session fermée pendant la lecture. |
| Réveil et recherche Windows Update | Une seule demande, relais absent, résultat incertain jamais renvoyé. |
| Retrait d’une fiche | 90 jours sans contact vérifiés dans Rust, copie récente exigée, nom recopié, serveur relu. |
| Cache WAPT | Inventaire changé entre-temps, fichier refusé, jonction, dossier absent. |

## Bureau Windows hébergé

Le bureau hébergé a repris le ZIP de la compilation indiquée, après contrôle de sa provenance et de son empreinte. Il a ouvert la console et l’atelier, enregistré les thèmes, importé les lieux et les codes, exporté le JSON et le ZIP privé, relu la configuration après réouverture et créé un tableau de supervision en démonstration. Le premier affichage WebView2 a pris 5 265 ms, sur un seul démarrage.

Le PC de recette hors domaine n’était pas joignable pendant cette livraison. Aucun passage n’y a eu lieu.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes sur les trois passages intégrés au ZIP. Les percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms |
| --- | ---: |
| Filtre cumulatif | 0,882 à 1,016 |
| Répartition des sites | 0,476 à 0,484 |
| Plan de vagues | 4,730 à 5,099 |

Sur le Mac, 1 392 tests de bibliothèque Rust, 133 suites JavaScript, 67 tests du préparateur, huit tests du vérificateur et dix scénarios Chromium ont réussi. Vingt erreurs ont été posées dans le code de ces outils pour éprouver les essais. Toutes ont été détectées.

Aucun domaine réel ni parc de production n’a été sollicité. Les droits, la réplication, les délégations et un vrai serveur WAPT restent à qualifier sur un banc isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-27

Le 31 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52995034199) du [code d12bfea](https://github.com/M4D135/WAPTEXT/commit/d12bfea919676127167cdcd35b5daec437f8d7c6) a validé **1 407 tests Rust, 118 suites JavaScript et 7 tests Python**. Le ZIP a ensuite été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/52998171935). Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

Archive portable `WAPTEXT-3.5-27-Portable-x64.zip` de 8 153 719 octets. L’empreinte SHA-256 est `7482bda9603bbe77503c1f8e93e13905aef1b48764a215a21a65b7d252fe77a6`. Le contrôle du contenu porte sur 34 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt.

## Contrôles de cette version

Le [tableau de reprise](REPRISE.md#vérifier-la-35-27) donne chaque comportement à conserver et son test. Les guides [Fiche du poste](FICHE-DU-POSTE.md) et [Ctrl + K, compte verrouillé et liens](RECHERCHE-ET-LIENS.md) décrivent ce que voit le technicien.

| Ajout de la 3.5-27 | Vérifications sur données simulées |
| --- | --- |
| Compte verrouillé | Événements simulés de plusieurs contrôleurs, poste absent du relevé ou porté par deux fiches, déverrouillage confirmé puis relu. |
| Fiche du poste | Constats classés avec leur source, donnée absente, inventaire ancien, liste partielle, deux fiches au même nom. |
| Notes et rappels | Deux fenêtres sur la même note, autre compte, autre serveur, effacement confirmé, export relu avant de partir. |
| Remplacement | Identifiant douteux, nom en double, liste non lue. Aucune étape ne vise l’ancien poste. |
| Ctrl + K et liens | Geste impossible expliqué, lien abîmé, cible absente ou renommée. Un lien ne porte ni serveur, ni compte, ni action. |

## Bureau Windows hébergé

Le bureau hébergé a repris le ZIP de la compilation indiquée, après contrôle de sa provenance et de son empreinte. Il a ouvert la console et l’atelier, enregistré les thèmes, importé les lieux et les codes, exporté le JSON et le ZIP privé, relu la configuration après réouverture et créé un tableau de supervision en démonstration. Le premier affichage WebView2 a pris 7 163 ms, sur un seul démarrage.

Le PC de recette hors domaine n’était pas joignable pendant cette livraison. Aucun passage n’y a eu lieu.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes sur les trois passages intégrés au ZIP. Les percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms |
| --- | ---: |
| Filtre cumulatif | 0,553 à 0,673 |
| Répartition des sites | 0,266 à 0,298 |
| Plan de vagues | 2,664 à 2,789 |

Sur le Mac, la dernière passe complète portait sur le commit 2cff232 : 1 337 tests de bibliothèque Rust, 117 suites JavaScript sur 118, 67 tests du préparateur, huit tests du vérificateur et dix scénarios Chromium ont réussi. Deux tests du moteur d’horaires demandent Windows. La suite en échec signalait un vrai défaut : dans la Console, Tab ne proposait plus les noms d’écran après `open`. Il est corrigé dans le code publié et les suites liées ont été rejouées. La compilation Windows ci-dessus rejoue tout. Dix erreurs posées dans le calcul du remplacement d’un poste ont toutes été détectées. La relecture a aussi trouvé un écran abandonné encore cité par la commande `pages`. Il est retiré du code publié et un essai compare désormais cette liste à celle de la page.

Aucun domaine réel ni parc de production n’a été sollicité. Les droits, la réplication, les délégations et un vrai serveur WAPT restent à qualifier sur un banc isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-26

Le 31 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52983410980) du [code 37c0d7c](https://github.com/M4D135/WAPTEXT/commit/37c0d7cb6b1542e61f51881770ac4e7da50493b6) a validé **1 376 tests Rust, 111 suites JavaScript et 7 tests Python**. Le ZIP a ensuite été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/52988251788). Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

Archive portable `WAPTEXT-3.5-26-Portable-x64.zip` de 8 032 876 octets. L’empreinte SHA-256 est `861ee1945e434c26e444255f157aef5ef4d5b6ecfc0c2b0a23fc6aa9fd935585`. Le contrôle du contenu porte sur 34 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt.

## Contrôles de cette version

Le [tableau de reprise](REPRISE.md#vérifier-la-35-26) donne chaque comportement à conserver et son test. Le guide de [Postes](POSTES.md) et celui de [la console](CONSOLE.md) décrivent ce que voit le technicien.

| Ajout de la 3.5-26 | Vérifications sur données simulées |
| --- | --- |
| Tableau de Postes | 2 844 et 10 000 postes fictifs, défilement, tri avec valeurs absentes, groupes, largeurs, clavier, copie, CSV, fonction coupée. |
| Recherche | Mêmes résultats par le texte, les menus, les colonnes et les vues. Valeur absente ou non mesurée jamais comptée comme bonne. |
| Vues | Reprise unique des filtres du tableau de bord, même nom, limite de vingt, suppression confirmée, refus dans Rust quand la fonction est coupée. |
| Aperçu et données masquées | Utilisateurs et adresses masqués à l’écran, dans la copie, l’export et l’impression. |
| Lecture | Densité, taille et contraste en clair et en sombre, dates à l’heure du poste, passage à l’heure d’été, code d’état inconnu. |
| Clavier | Quarante-cinq raccourcis rejoués touche par touche, retour du curseur après chaque fenêtre. |
| Clic droit et impression | Aucun envoi depuis un menu, cible unique, objet sans geste, aperçu relu page par page en PDF. |

## Bureau Windows hébergé

Le bureau hébergé a repris le ZIP de la compilation indiquée, après contrôle de sa provenance et de son empreinte. Il a ouvert la console et l’atelier, enregistré les thèmes, importé les lieux et les codes, exporté le JSON et le ZIP privé, relu la configuration après réouverture et créé un tableau de supervision en démonstration. Le premier affichage WebView2 a pris 10 571 ms, sur un seul démarrage.

Le PC de recette hors domaine n’était pas joignable pendant cette livraison. Aucun passage n’y a eu lieu.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes sur les trois passages intégrés au ZIP. Les percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms |
| --- | ---: |
| Filtre cumulatif | 0,950 à 1,225 |
| Répartition des sites | 0,532 à 0,649 |
| Plan de vagues | 5,235 à 6,225 |

Sur le Mac, la dernière passe complète portait sur le commit 10ef30b : 1 305 tests de bibliothèque Rust, 111 suites JavaScript, 67 tests du préparateur, huit tests du vérificateur et dix scénarios Chromium ont réussi. Deux tests du moteur d’horaires demandent Windows. Les dix suites touchées par la dernière correction ont été rejouées ensuite. La compilation Windows ci-dessus rejoue tout sur le code publié. Trente erreurs ont été posées dans le code de cette version pour éprouver les essais. Vingt-neuf ont été vues du premier coup, la dernière après ajout d’un essai. Une première construction définitive a échoué sur l’essai de la densité. Le défaut était réel : l’affichage « Très compact » ne resserrait pas les lignes de Postes. Il est corrigé dans le code publié.

Aucun domaine réel ni parc de production n’a été sollicité. Les droits, la réplication, les délégations et un vrai serveur WAPT restent à qualifier sur un banc isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-25

Le 31 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52966035212) du [code 258729a](https://github.com/M4D135/WAPTEXT/commit/258729af513c6913530865b6e84090823b449086) a validé **1 346 tests Rust, 92 suites JavaScript et 7 tests Python**. Le ZIP a ensuite été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/52969815948). Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

Archive portable `WAPTEXT-3.5-25-Portable-x64.zip` de 7 899 791 octets. L’empreinte SHA-256 est `612d99291cf977b017dce4491789ad378387fa492490c524b96ad290deff9bee`. Le contrôle du contenu porte sur 34 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt.

## Contrôles de cette version

Le [tableau de reprise](REPRISE.md#vérifier-la-35-25) donne chaque comportement à conserver et son test. Le [guide de la console](CONSOLE.md), celui du [tableau de bord](TABLEAU-DE-BORD.md) et la [ligne de commande](LIGNE-DE-COMMANDE.md) décrivent ce que voit le technicien.

| Ajout de la 3.5-25 | Vérifications sur données simulées |
| --- | --- |
| Lectures sans blocage | Trois lectures WAPT, quatre lectures de poste et une lecture d’annuaire en même temps, la suivante en attente. Résultat jeté après une déconnexion ou un changement de compte. Arrêt d’une seule lecture. Écritures seules et dans l’ordre. |
| Coupure du serveur | Session expirée, refus, limite de demandes, erreur, serveur muet. Postes, cases et filtres gardés. Aucun envoi depuis un relevé périmé, même avec une question déjà ouverte. |
| Relevé gardé sur ce PC | Accord demandé une fois, durée, effacement, autre compte, autre serveur, fichier abîmé ou déplacé. Consultation seule. Chiffrement Windows remplacé par un coffre fictif. |
| Sélection et dernière vue | Poste renommé, réinstallé, en double ou sans identifiant sûr : signalé, jamais recoché. Vue refusée si elle contient une cible, une case ou une saisie. |
| Lecture seule et masquage | Chaque action, opération et commande rangée dans une liste fermée, y compris en tâche de fond. Valeurs relues effacées, même arrivées pendant le masquage. |
| Reçus et journal | Coupure à chaque étape d’un envoi, reçu abîmé, deux fenêtres, déconnexion. Rien n’est renvoyé tout seul. |
| Confirmations et erreurs | Effets, valeurs avant et après, délai de deux minutes, état réel de l’envoi, raison d’un bouton grisé. |
| Connexion | Chaque refus connu avec son geste, délai demandé par le serveur, carnet de serveurs, test de lecture sans compte ni cookie. |
| Chiffres du parc | Âge, source et définition de chaque mesure. Un nombre ouvre exactement les postes qu’il compte. Une donnée absente vaut « – », jamais 0. Un relevé partiel est annoncé. |
| Ligne de commande | Huit commandes de lecture ajoutées, sortie CSV, contrôle avec code de sortie stable. |

### Lectures réelles de Windows

La machine de construction a aussi joué neuf essais contre son propre Windows. Huit ont réussi. Ils couvrent les douze diagnostics de la boîte à outils et les lectures qui serviront aux prochains outils du poste : services, file d’impression, protection, profils, arrêts anormaux et stratégies. Les dix gestes de modification y sont refusés quand la cible est le poste du technicien.

Le neuvième, sur le contrôle rapide, s’est arrêté sur une erreur de l’essai, qui cherchait un champ sous un autre nom. Il ne compte pas comme une preuve. Le cache et les journaux WAPT n’ont pas pu être lus, car WAPT n’est pas installé sur cette machine.

## Bureau Windows hébergé

Le bureau hébergé a repris le ZIP de la compilation indiquée, après contrôle de sa provenance et de son empreinte. Il a ouvert la console et l’atelier, enregistré les thèmes, importé les lieux et les codes, exporté le JSON et le ZIP privé, relu la configuration après réouverture et créé un tableau de supervision en démonstration. Le premier affichage WebView2 a pris 5 617 ms, sur un seul démarrage.

Le PC de recette hors domaine n’était pas joignable pendant cette livraison. Aucun passage n’y a eu lieu.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes sur les trois passages intégrés au ZIP. Les percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms |
| --- | ---: |
| Filtre cumulatif | 0,885 à 1,204 |
| Répartition des sites | 0,461 à 0,517 |
| Plan de vagues | 4,890 à 7,021 |

Pendant la compilation, trois suites JavaScript tournent en même temps. L’une d’elles a dépassé son seuil de durée : 682 ms au lieu de 600 pour chercher les doublons parmi 10 000 postes. Rejouée seule, elle a réussi.

Sur le Mac, 1 274 tests de bibliothèque Rust, 92 suites JavaScript, 67 tests du préparateur, huit tests du vérificateur et dix scénarios Chromium ont réussi. Deux tests du moteur d’horaires ne réussissent que sous Windows. Pendant le développement, 432 erreurs ont été posées dans le code, une à une ou par petits lots. Un test a échoué à chaque fois, parfois après ajout d’un test manquant.

Aucun domaine réel ni parc de production n’a été sollicité. Les droits, la réplication, les délégations et un vrai serveur WAPT restent à qualifier sur un banc isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-24

Le 30 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52846354138) du [code 5eb03d9](https://github.com/M4D135/WAPTEXT/commit/5eb03d986d4dee1a4ce26f51ac4bf48a3281a14e) a validé **1 062 tests Rust, 54 suites JavaScript et 7 tests Python**. Le ZIP a ensuite été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/52849986026). Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

Archive portable `WAPTEXT-3.5-24-Portable-x64.zip` de 6 094 442 octets. L’empreinte SHA-256 est `2b8105335a4d6fdec137315aa005a7b274cf674ed669f7bb28139e1ab794e470`. Le contrôle du contenu porte sur 34 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Les commits suivants ne modifient que des guides absents du paquet. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt.

## Contrôles de l’annuaire

Les [onze contrôles](ANNUAIRE.md#rejouer-les-onze-contrôles-sur-un-annuaire-fictif) sont rejoués pour la première fois dans la page livrée, sous Windows comme sur Mac. Le contrôleur natif de la console répond avec ses vrais contrôles. Seuls l’annuaire et les services Windows sont remplacés, en mémoire.

| Ajout de la 3.5-24 | Vérifications sur données simulées |
| --- | --- |
| Lecture d’un seul champ | Champ renseigné, vide, à plusieurs valeurs, protégé ou illisible. Résultat effacé au changement de fiche, de compte, d’unité, de page et de réglage. Aucune valeur dans les copies, les reçus ni l’historique. |
| Édition technique | Interrupteur séparé de la fiche courante, y compris pour un aperçu déjà préparé. Texte trop long signalé avant l’envoi, collé, saisi ou glissé. |
| Options de compte | Renforcements seuls. Chaque refus donne sa cause avant l’aperçu, à la confirmation et à l’envoi. L’exception d’expiration demande une échéance connue. |
| Listes masquées | Un groupe ou une unité dont les liens sont illisibles n’est plus tenu pour vide. La suppression, le déplacement et le retrait s’arrêtent avant l’envoi. |
| Pannes | Réponse perdue, coupure, révision dépassée, changement concurrent. Aucune écriture n’est relancée d’office. |

## Contrôles du parc

Dix-sept défauts du parc ont été reproduits sur données fictives, puis corrigés. Le [tableau de reprise](REPRISE.md#vérifier-la-35-24) donne le comportement à conserver et le test associé. Ils portent sur les vagues et leur suivi, l’actualisation automatique, les fonctions désactivées, l’import des lieux et des codes, le fichier maître, les réglages, la supervision et les exports.

## Bureau Windows hébergé

Le bureau hébergé a repris le ZIP de la compilation indiquée, après contrôle de sa provenance et de son empreinte. Il a ouvert la console et l’atelier, enregistré les thèmes, importé les lieux et les codes, exporté le JSON et le ZIP privé, relu la configuration après réouverture et créé un tableau de supervision en démonstration. Le premier affichage WebView2 a pris 4 997 ms, sur un seul démarrage. La [compilation](https://github.com/M4D135/WAPTEXT/actions/runs/52846354138) avait auparavant rejoué les onze contrôles de l’annuaire dans la page assemblée, sous Windows.

Le PC de recette hors domaine n’était pas joignable pendant cette livraison. Aucun passage n’y a eu lieu. Les scénarios Edge, le second passage des 16 recettes CLI et les mesures locales sur ce poste restent à refaire avec ce ZIP.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes sur les trois passages intégrés au ZIP. Les médianes et percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms |
| --- | ---: |
| Filtre cumulatif | 0,868 à 1,442 |
| Répartition des sites | 0,470 à 0,694 |
| Plan de vagues | 5,413 à 5,992 |

Sur le Mac, 953 tests de bibliothèque Rust, 54 suites JavaScript, huit tests du vérificateur et dix scénarios Chrome ont réussi. Cinquante-cinq protections ont été retirées une à une, 41 en Rust et 14 dans la page. Un test a échoué à chaque fois.

Aucun domaine réel ni parc de production n’a été sollicité. La [grille de couverture](COUVERTURE-ANNUAIRE.md) compte 43 parcours acquis, deux bornés par décision et deux hors périmètre sur 47. Les droits, la réplication et les délégations restent à qualifier dans un domaine de test isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-23

Le 30 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52790785482) du [code dc53041](https://github.com/M4D135/WAPTEXT/commit/dc53041c51630510ee2d54e48b36f488246a947f) a validé **907 tests Rust, 51 suites JavaScript et 7 tests Python**. Le ZIP a été testé sur un [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/52794404854) et sur un PC Windows hors domaine. Toutes les données de parc et d’annuaire employées pour ces vérifications sont fictives.

[Archive portable](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-23/WAPTEXT-3.5-23-Portable-x64.zip) de 6 040 906 octets. L’empreinte SHA-256 est `f752b7797660179d6eac96fb3ca3300d6b45e982aff06e4cc112f10caf977782`. Le contrôle du contenu porte sur 34 fichiers dont trois exécutables, deux chargeurs WebView2, les recettes CLI, les mesures et l’interface assemblée.

Le commit testé contient tout le code livré. Les commits suivants ajoutent les guides et les outils de recette hors paquet. Les [huit tests du vérificateur](../Tests/test_verifier_portable.py) et les [dix scénarios de navigateur](../Tests/recette-navigateur.py) ont été rejoués localement. Le contrôle de l’archive compare aussi son interface à l’assemblage du dépôt. Le compilateur Windows signale un import inutilisé et six avertissements de code inutilisé dans les tests.

## Contrôles de l’annuaire

| Parcours | Vérifications sur données simulées |
| --- | --- |
| Comptes | Sélection de plusieurs protections, refus des combinaisons incompatibles, contrôle de l’état avant envoi et comparaison des indicateurs après l’intervention. |
| Propriétés | Catalogue de 18 propriétés LDAP, refus d’un attribut inconnu, syntaxe et bornes du schéma, refus des valeurs multiples et des extensions inéligibles. |
| Groupes | Membres directs et principaux, signaux de protection, contrôle de la liste des membres et de la révision pour un déplacement. |
| Unités et retrait | Chemins avec ponctuation, révision, identité du parent et du contrôleur, délai et confirmations. Traitement distinct des résultats incertains. |
| Contrôleurs et droits | Sélection bornée des sources, traitement des accès incomplets et tableau des prérequis. Les services et la réplication en situation réelle restent à vérifier. |
| Copies locales | Cadence, rotation et conservation. Comparaison par unité et refus d’une fusion trompeuse en cas de structure incompatible ou d’horloge incohérente. |

Sur le Mac, 790 tests de bibliothèque Rust et 51 suites JavaScript ont réussi. Clippy a terminé avec 30 avertissements, dont des suggestions de simplification. Dix scénarios d’interface ont également été exécutés dans Chrome, avec les mêmes jeux fictifs que sur le PC.

## Deux bureaux Windows

- Le bureau hébergé a repris le ZIP de la compilation indiquée, avec ses exécutables, la WebView, les préférences, les imports et les sorties de configuration.
- Sur le PC, le contrôle d’empreinte précède l’extraction dans un dossier de recette isolé. Le lancement du portable, les dialogues, l’export privé, la réimportation et la conservation des rattachements après redémarrage ont été vérifiés. La recette automatisée sur GitHub a validé les 16 recettes du ZIP.
- Les dix scénarios Edge couvrent les logiciels et les identifiants, les lieux, les titres des rapports, la fiche utilisateur, les relations, le retrait direct d’un membre, les dialogues de mot de passe, la création et le retrait d’un groupe et l’espace local. La fiche contrôle aussi les limites de saisie des 18 propriétés et les cases de renforcement proposées. Les réponses d’annuaire et les confirmations sont simulées.
- Sur ce PC, le premier affichage WebView2 a été signalé en 2 541 ms, contre 4 884 ms sur le bureau hébergé. Chaque durée provient d’un seul démarrage. La carte a utilisé son fond de repli sur le PC. Le chargement photo et plan en ligne n’est donc pas attesté pour ce passage. Le retour au rendu local a conservé la configuration.
- Après la recette d’interface, la liaison au PC s’est interrompue. Le second passage des 16 recettes CLI, les mesures locales et le retrait du dossier isolé restent à confirmer. La sonde de test du bureau a été retirée.

## Performances du portable

Chaque série utilise 2 844 postes fictifs, cinq échauffements et 50 mesures. Le tableau donne le 95ᵉ percentile en millisecondes. La colonne GitHub regroupe les trois passages intégrés au ZIP, dont les médianes et percentiles ont été recalculés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

| Calcul | GitHub Windows, plage en ms | PC de recette, ms |
| --- | ---: | ---: |
| Filtre cumulatif | 0,924 à 1,436 | Indisponible |
| Répartition des sites | 0,455 à 0,515 | Indisponible |
| Plan de vagues | 5,282 à 6,729 | Indisponible |

Aucun domaine réel ni parc de production n’a été sollicité. La [grille de couverture](COUVERTURE-ANNUAIRE.md) compte 43 acquis et deux partiels, avec deux exclusions. Les [onze contrôles complémentaires](ANNUAIRE.md#contrôles-complémentaires-de-la-35-23) restent à réaliser dans un domaine de test isolé avant de retirer un outil existant.

## Historique de recette de la 3.5-22

**Complément du 30 décembre.** Après rétablissement de la liaison au PC de recette, les 16 recettes CLI et les mesures ont réussi. Le répertoire isolé de cette version a été retiré. Le texte ci-dessous décrit le premier passage.

Le 30 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52771287863) du [code fb5bcb3](https://github.com/M4D135/WAPTEXT/commit/fb5bcb379b5b2d60c1946aad0472db03fd490b57) a validé 867 tests Rust, sept tests Python du moteur d’horaires et 51 suites JavaScript. La cible de tests de la bibliothèque signale six avertissements de code inutilisé. L’archive de 5 945 191 octets contient 34 fichiers, dont trois exécutables et 16 recettes CLI. Son SHA-256 est `af2892d6b4562a671814696dbed28690942abceffbf5ed2fee392f27c254ee3c`.

Le [premier essai du test de durée](https://github.com/M4D135/WAPTEXT/actions/runs/52769366560) a échoué sur un Windows démarré depuis moins de trente minutes. La simulation reculait l’horloge monotone au-delà de son origine. Elle avance désormais la date de lecture jusqu’à la limite exacte et vérifie l’affichage une milliseconde avant l’échéance puis sa disparition à l’échéance. Le seuil reste fixé à trente minutes.

## Ce qui a été vérifié

| Contrôle | Constat |
| --- | --- |
| Inventaire | Jeux de logiciels fictifs, champs absents, lignes sans nom, regroupement des paquets et affichage d’un résultat vide. Le serveur réel du poste signalé n’a pas été interrogé. |
| UUID | Fiches manquantes, partagées ou invalides. Le filtre montre les seules fiches concernées, sans sélection. Contrôle du recalcul à l’actualisation. |
| Affichage | Les trois panneaux restent visibles malgré le refus d’enregistrement et l’affichage peut être enregistré à la tentative suivante. Les paramètres du thème conservent leur retour arrière. Trois clics rapides sur les panneaux ont aussi été testés dans Chrome, à 1 280, 1 920 et 3 440 pixels. Le dernier choix reste affiché. |
| Reprise | Réservation avant envoi, interruption simulée, concurrence entre deux fenêtres, aperçu invalide, retrait d’une liste et restauration de sauvegarde sans réintroduction des comptes traités. |
| Diagnostic | Historique des identités, interruption de la comparaison matérielle sur incohérence, constat de stratégies, rapprochement de services et de réplication, mesures agrégées. |
| Comptes et périmètre | Sélections filtrées, alertes de copie, recensement et unités indépendantes. Les tests refusent les branches remplacées, les doublons et les réponses incomplètes au classement d’un relevé. |
| Modifications | Brouillon multichamp, expiration et suspension d’une série. Les scénarios contrôlent la révision, le GUID et la confirmation cible par cible. Les écritures dans un domaine sont simulées. |
| Groupes | Comparaison des chemins observés, vérification des étapes communes, refus des étapes incohérentes et confirmation par paire. La sortie de délégation ne présume aucun droit effectif. |
| Filtres et affectations | Un fichier modifié après prévisualisation bloque la fusion. L’import conserve les choix locaux et interdit les identifiants absents ou de mauvais type. Les fichiers d’essai utilisent des GUID fictifs. |
| Campagnes | Reprise après changement de campagne, refus d’une septième campagne, retrait confirmé et réglages par type. La sélection d’un profil conserve les horaires. Dans Chrome, les 17 champs sont présents en 1 280 × 720, 1 920 × 1 080 et 3 440 × 1 440. Aucun débordement horizontal constaté pour la collecte, la bibliothèque ou le formulaire de réglages. |
| Compatibilité | Sur Mac, 752 tests de bibliothèque Rust et 51 suites JavaScript dans Chrome. Clippy termine avec 27 avertissements sur la bibliothèque, dont des suggestions de simplification. La compilation croisée depuis le Mac a échoué dans la dépendance native aws-lc-sys. Le ZIP provient exclusivement du banc GitHub Windows. |

## Mesures intégrées au ZIP

GitHub Actions a exécuté les 16 recettes CLI du ZIP en mode démonstration. Sur 2 844 postes fictifs, les trois passages Windows comprennent chacun cinq échauffements et 50 mesures par opération. Le 95ᵉ percentile se situe entre 0,805 et 1,193 ms pour le filtre cumulatif, entre 0,379 et 0,383 ms pour la répartition des sites et entre 4,760 et 8,989 ms pour la préparation des vagues. Les calculs ont été revérifiés dans les trois fichiers JSON livrés. Ces durées mesurent les calculs locaux, hors réseau et rendu de la fenêtre.

## Deux essais du même ZIP

La [recette sur le bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/52774283270) utilise l’archive de la compilation indiquée ci-dessus. Le contrôle porte sur les exécutables, le lancement WebView2, les dialogues, l’enregistrement des préférences, les imports et les reçus d’export.

Sur le PC Windows de recette, l’archive a été extraite dans un dossier isolé après contrôle de son empreinte. La réouverture et la lecture de la configuration en ligne de commande ont été vérifiées. Les dix scénarios Edge ont réussi. La connexion au banc s’est interrompue après les contrôles d’interface. Le second passage des 16 recettes et les mesures supplémentaires sur ce PC ne sont donc pas validés. Le scénario Inventaire vérifie la navigation en lecture seule, l’ouverture des quatre fiches UUID fictives et la recherche dans un inventaire logiciel simulé. Les vues de l’annuaire utilisent des réponses simulées de la console. Le scénario de l’espace local passe par les commandes de campagne, la bibliothèque, l’import, le focus sur **Annuler**, les profils de collecte et la restauration.

Les fonds photo et plan ont été affichés sur ce PC. Le retour hors ligne a conservé le fichier de configuration intact. Le scénario Edge de la carte utilise une image simulée.

La [matrice des 47 parcours](COUVERTURE-ANNUAIRE.md) décrit les limites. Aucun compte de production n’a été utilisé. Les écritures, l’héritage des autorisations, les réponses de plusieurs contrôleurs et les droits des comptes délégués restent à qualifier selon le [protocole de recette sur domaine de test](ANNUAIRE.md#recette-sur-un-domaine-de-test).

## Historique de recette de la 3.5-21

Le 30 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52744092877) du [code 7dda164](https://github.com/M4D135/WAPTEXT/commit/7dda164fdab1c8555d98d0dfed180a2402359601) a validé 806 tests Rust, sept tests Python du moteur d’horaires et 51 suites JavaScript. Le compilateur signale six avertissements de code inutilisé dans la cible de tests de la bibliothèque. L’archive de 5 804 932 octets contient 34 fichiers, dont trois exécutables et 16 recettes CLI. Son SHA-256 est `7aa4370cc3ae89699f58f69cf4f0aad6696d07c5a6acf9d13c89c40688ca9f74`.

## Ce qui a été vérifié

| Contrôle | Constat |
| --- | --- |
| Comptes et périmètre | Sélections filtrées, alertes de copie, recensement et unités indépendantes. Les tests refusent les branches remplacées, les doublons et les réponses incomplètes au classement d’un relevé. |
| Modifications | Brouillon multichamp, expiration et suspension d’une série. Les scénarios contrôlent la révision, le GUID et la confirmation cible par cible. Les écritures dans un domaine sont simulées. |
| Groupes | Comparaison des chemins observés, vérification des étapes communes, refus des étapes incohérentes et confirmation par paire. La sortie de délégation ne présume aucun droit effectif. |
| Filtres et affectations | Un fichier modifié après prévisualisation bloque la fusion. L’import conserve les choix locaux et interdit les identifiants absents ou de mauvais type. Les fichiers d’essai utilisent des GUID fictifs. |
| Campagnes | Reprise après changement de campagne, refus d’une septième campagne, retrait confirmé et réglages par type. La sélection d’un profil conserve les horaires. Dans Chrome, les 17 champs sont présents en 1 280 × 720, 1 920 × 1 080 et 3 440 × 1 440. Aucun débordement horizontal constaté pour la collecte, la bibliothèque ou le formulaire de réglages. |
| Compatibilité | Sur Mac, 693 tests de bibliothèque Rust et 51 suites JavaScript dans Chrome. La compilation Windows de référence s’exécute sur le banc GitHub Windows. |

## Mesures intégrées au ZIP

Sur 2 844 postes fictifs, les trois passages Windows comprennent chacun cinq échauffements et 50 mesures par opération. Le 95ᵉ percentile se situe entre 0,746 et 0,851 ms pour le filtre cumulatif, entre 0,357 et 0,557 ms pour la répartition des sites et entre 4,092 et 7,392 ms pour la préparation des vagues. Les calculs ont été revérifiés sur les échantillons de l’archive. Ces temps locaux excluent le réseau et les réponses des contrôleurs.

## Deux essais du même ZIP

La [recette sur le bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/52746756364) utilise l’archive de la compilation indiquée ci-dessus. Le contrôle porte sur les exécutables, le lancement WebView2, les dialogues, l’enregistrement des préférences, les imports et les reçus d’export.

Sur le PC Windows de recette, l’archive a été extraite dans un dossier isolé après contrôle de son empreinte. Les essais natifs ont été complétés par les 16 recettes CLI et neuf scénarios Edge. Les vues de l’annuaire utilisent des réponses simulées de la console. Le scénario de l’espace local passe par les commandes de campagne, la bibliothèque, l’import, le focus sur **Annuler**, les profils de collecte et la restauration.

Sur le PC de recette, l’essai du fond de carte en ligne a utilisé le repli local. Le retour hors ligne a conservé le fichier de configuration intact. Le scénario Edge de la carte utilise une image simulée. La réception d’un fond en ligne sur ce PC reste à vérifier.

La [matrice des 47 parcours](COUVERTURE-ANNUAIRE.md) décrit les limites. Aucun compte de production n’a été utilisé. Les écritures, l’héritage des autorisations, les réponses de plusieurs contrôleurs et les droits des comptes délégués restent à qualifier selon le [protocole de recette sur domaine de test](ANNUAIRE.md#recette-sur-un-domaine-de-test).

## Historique de recette de la 3.5-20

Le 30 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52734194989) du [code 4117810](https://github.com/M4D135/WAPTEXT/commit/411781073e45e46edb338ad53e706d2aba90fbef) a réussi avec 746 tests Rust, sept tests Python du moteur d’horaires et 51 suites JavaScript. Le compilateur signale encore un import inutilisé et du code inutilisé dans les cibles de test. Le ZIP portable de 5 646 278 octets contient 34 fichiers, dont trois exécutables et 16 recettes CLI. Son SHA-256 est `04f80252193036b35c551dc35186925d093897582148cf9a863f279f1156e0cf`.

## Annuaire et supervision

| Contrôle | Constat |
| --- | --- |
| Recherche et vues | DN complet, contrôle de branche et de type, refus des descendants sans option, conservation et restauration des vues de colonnes par type. |
| Recensement | Reprise après réouverture, contrôle des GUID, limites de volume et lectures partielles. Le test du parseur natif s’arrête avant tout accès LDAP. |
| Procédures et partage | Suivi actif, fenêtres concurrentes, comparaison de groupes incomplets et contrôle des limites. Validation du format du filtre, aperçu du conflit, annulation et refus après changement de révision. |
| Stockage Windows | Premier enregistrement dans un dossier temporaire, conservation du fichier INI témoin, sauvegardes protégées manuelle et automatique, restauration, copie de protection et isolement du périmètre. |
| Supervision et exports | Catalogue local chargé avec le parc, indicateurs AD et sondes, seuils, expiration, changement d’identité, composition des diapositives et exports sur données fictives. |
| Compatibilité | Sur Mac, 633 tests de bibliothèque Rust et 51 suites JavaScript. Les pages de la carte, de la connexion et du déploiement ont été rejouées sur données de test. |

## Contrôles du portable

La [recette sur le bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/52736867691) porte sur l’archive de la compilation indiquée ci-dessus. Elle contrôle notamment le lancement WebView2, les dialogues, les importations, les exportations et la conservation des réglages.

Le PC Windows de recette a reçu une extraction isolée du même ZIP. Les contrôles natifs couvrent le démarrage, le fichier maître portable, la présentation et la carte sur données fictives. Les 16 recettes CLI et les neuf scénarios Edge ont abouti. Dans le scénario d’annuaire, Edge rejoue des réponses simulées de l’application pour vérifier le partage du filtre, les procédures, les indicateurs, l’import hors ligne et le focus sur **Annuler** lors de la restauration.

Les essais ne qualifient ni les délégations ni les écritures sur un annuaire réel. Le [périmètre des 47 parcours](COUVERTURE-ANNUAIRE.md) et le [protocole de recette en domaine de test](ANNUAIRE.md#recette-sur-un-domaine-de-test) restent les références avant tout remplacement.

## Historique de recette de la 3.5-19

Le 30 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52724317142) du [code f4601db](https://github.com/M4D135/WAPTEXT/commit/f4601db670eb5c3642de4c4332084dd212970c18) a réussi avec 700 tests Rust, sept tests Python du moteur d’horaires et 50 suites JavaScript. Le compilateur signale encore un import inutilisé et du code inutilisé dans les cibles de test. L’archive de 5 490 679 octets contient 34 fichiers, dont trois exécutables et 16 recettes CLI. Son SHA-256 est `7a91b3a97b4640980f5528961d1dffcf3d3285ae2f8dae0dad7a8c856a5d787b`.

## Carte, tableau de bord et supervision

| Contrôle | Constat |
| --- | --- |
| Tableau de bord | Chromium à 3 440 × 1 440 et 3 840 × 2 160. Une alerte reste visible et la grille remplit l’espace sous les filtres. Défilement interne et pagination conservés. |
| Supervision | Graphiques agrandis, alerte unique à l’écran et conservée dans le contexte des présentations. Les deux fiches qui partagent un même UUID sont comptabilisées. |
| Sites et carte | Cas de 26 lieux et 2 844 postes fictifs, bascule liste et carte, trois colonnes en grande largeur, agrandissement, périmètres et lot. La carte vide permet de revenir à la configuration. |
| Fonds simulés | Le pont de test vérifie l’annulation sans demande, le chargement d’une image synthétique, le retour hors ligne et le repli en absence d’image. Aucun service externe dans les tests automatisés du dépôt. |
| Cadrage | Rust vérifie la zone arrondie, la position du centre et le refus des couches arbitraires. À part, le client Rust a reçu deux images JPEG réelles de la Géoplateforme depuis le Mac sur des zones publiques. |

## ZIP testé sur deux bureaux

Le [bureau Windows hébergé](https://github.com/M4D135/WAPTEXT/actions/runs/52727271624) a contrôlé la provenance, l’empreinte, le démarrage WebView2, les dialogues de fichiers, la persistance du thème, les imports et exports, la relecture des rattachements et la présentation de démonstration.

Sur le PC Windows de recette, une extraction isolée du même ZIP a chargé les trois fiches fictives issues des imports. La console native a proposé l’accord pour l’accès externe. Après une annulation, le test a confirmé la demande puis vérifié dans WebView2 le passage au crédit des photographies aériennes, au crédit du plan IGN, puis le retour hors ligne et la conservation de l’empreinte du fichier maître. Il s’agit du contrôle de l’affichage du fond, sans mesure de la précision géographique. Le tri, la duplication annulée, la suppression d’une fiche fictive et sa restauration ont aussi été contrôlés.

Les neuf scénarios Edge avec pont simulé ont réussi, dont celui de la carte en 3 440 × 1 440 avec image fictive et référentiel vide. Les 16 recettes CLI ont abouti. Aucun inventaire privé ni poste de production n’a participé aux essais. L’accès aux fonds distants reste tributaire du réseau de chaque poste.

## Historique de recette de la 3.5-18

Le 30 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52718028882) du [code 548dc4b](https://github.com/M4D135/WAPTEXT/commit/548dc4ba8d7269624a0f9389b1f8c56e821a8be3) a réussi avec 698 tests Rust, sept tests Python du moteur d’horaires et 50 suites JavaScript. Le compilateur signale toujours un import inutilisé dans le lecteur de stratégie LDAP. Le ZIP contient 34 fichiers, dont trois exécutables et 16 recettes.

## Connexion Kerberos et certificat temporaire

La recette locale de `http::sso_tests` reproduit le cas où le serveur accepte la connexion, confirme le cookie et la version, puis renvoie HTTP 401 sur la lecture du compte. Le ticket SSPI et le compte sont fictifs. L’échange TLS, la demande de signature et le contrôle du certificat sont exécutés avec une autorité éphémère en mémoire.

1. Le serveur compare le nom court de la demande initiale au nom qualifié attendu pour la session.
2. Après le premier refus, il vérifie le cookie de session, contrôle la signature de la nouvelle demande et vérifie que le nom commun correspond exactement au compte authentifié. Le ticket initial n’est pas renvoyé.
3. Il signe le certificat et exige sa présentation pour les deux lectures suivantes. Il vérifie que le certificat présenté en TLS est bien celui qu’il a délivré.
4. Le client contrôle de nouveau le serveur et le compte. Une réponse de refus, un certificat absent ou invalide, un changement de serveur ou d’identité et une deuxième erreur 401 arrêtent la connexion.

La [recette sur bureau Windows éphémère](https://github.com/M4D135/WAPTEXT/actions/runs/52720983857) a contrôlé le ZIP et son empreinte, les fenêtres de fichiers, les exports, la persistance du thème et la relecture des rattachements. La copie identique sur un PC Windows de recette a passé les contrôles WebView2, les imports, la réouverture et les 16 recettes CLI sur données fictives.

Ce test ne valide pas les politiques de certificat ou la délégation d’un domaine réel. Pour un essai sur domaine de recette, vérifier le chargement du parc avec **Session Windows** puis se déconnecter. Le détail des étapes figure dans le [guide du SSO](CONFIGURATION.md#certificat-temporaire-et-erreur-http-401).

## Historique de recette de la 3.5-17

Le 30 décembre 2026, la [compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52713393482) du [code d99f1d9](https://github.com/M4D135/WAPTEXT/commit/d99f1d9eff9a3886914fc2c82d3fa3835694ad99) a réussi avec 695 tests Rust, sept tests Python du moteur d’horaires et 50 suites JavaScript. Le compilateur signale un import inutilisé dans le lecteur de stratégie LDAP. Le ZIP contient 34 fichiers, dont trois exécutables et 16 recettes.

## Connexion par session Windows

Les tests Rust de `http::sso_tests` ouvrent une connexion HTTPS sur la boucle locale avec un certificat éphémère. Le ticket SSPI est fictif. La réponse reproduit le contrat WAPT Enterprise 2.7.0.19718. Le serveur de test exige un cookie propre à chaque étape et vérifie que les demandes suivantes ne renvoient pas le ticket.

- La réponse de connexion sans en-tête d’authentification est suivie d’une vérification du serveur et de la session avant toute lecture de l’inventaire.
- Un ping anonyme, un identifiant de serveur absent, une méthode, un compte ou une date différents interrompent le parcours.
- Un jeton Negotiate illisible ou en double, une négociation interrompue et une réponse 2.6.1 sans preuve échouent.
- Les contrôles de version des écritures restent actifs. Aucune opération sur un parc ni sur un compte de domaine réel.

La [recette sur bureau Windows éphémère](https://github.com/M4D135/WAPTEXT/actions/runs/52715234368) a vérifié l’empreinte du ZIP, les dialogues de fichiers, les imports, l’export JSON et ZIP, le thème portable et la relecture des rattachements après réouverture.

Le ZIP identique a également été relu sur un PC Windows de recette. Le lancement, les dialogues, la réouverture, les imports de sites, les rattachements, la persistance du thème, les contrôles d’interface et les 16 recettes CLI sur données fictives ont réussi.

Pour la validation sur un domaine de recette, utiliser le même compte Windows dans la console officielle et WAPTEXT. Vérifier le nom DNS et la CA du profil puis choisir **Session Windows**. Contrôler l’identité affichée et le chargement du parc. Se déconnecter et recommencer. Ne joindre aucun en-tête, identifiant, cookie ou certificat au rapport. Ce contrôle avec un vrai ticket de domaine reste à effectuer.

## Historique de recette de la 3.5-16

Le 29 décembre 2026, [GitHub Actions sur Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52606150832) a construit le [code f779433](https://github.com/M4D135/WAPTEXT/commit/f779433). Le [test sur le bureau Windows](https://github.com/M4D135/WAPTEXT/actions/runs/52609201127) réutilise le ZIP issu de cette compilation. La [recette 3.5-15](https://github.com/M4D135/WAPTEXT/blob/v3.5-15/docs/RECETTE-WINDOWS.md) reste disponible.

## Parc WAPT & AD

Les essais AD utilisent des identités fictives. Ils vérifient entre autres le refus des objets remplacés, le contrôle du parent d’une unité, la réservation du reçu, les droits inconnus, les séries interrompues, les filtres par GUID et SID et le calcul des données agrégées. Le parcours de sélection dans Chromium contrôle aussi la copie, les notes et les commandes d’export sur un pont simulé. Le test Windows de protection des copies utilise des fragments en mémoire.

Les 19 expressions de la table des propriétés et des équivalences du guide sont acceptées par le parseur Rust. À 510, 800 et 1 366 pixels, les cinq vues du bilan, des copies, de l’assistance, de l’entretien et de la collecte ont été contrôlées dans Chromium sur des données de test.

Aucun appel à un domaine réel. Les délégations, les refus de stratégie, les modifications depuis une autre console et la réplication restent à qualifier.

La gestion des groupes a été testée sur des groupes fictifs. Les contrôles portent sur l’identité de l’unité, le nom, la portée, la catégorie, les liens visibles, la consommation de l’aperçu et les confirmations. Une interruption de session laisse le résultat à vérifier. Un refus explicite constitue un échec. La saisie d’un autre identifiant, même avec une seule majuscule différente, bloque la suppression. Les tests de fiches vérifient l’activité, les échéances distinctes, le responsable et les observations de session.

Les parcours conservés de la version 3.5-15 couvrent les filtres LDAP, la reprise des critères, les cinq interrupteurs, le contrôle du lien dans les deux sens et les listes de membres incomplètes. Le test du dialogue Windows vérifie les champs masqués, le refus à vide et l’annulation sans mot de passe. Les réponses et les identités AD sont simulées. Les opérations sur un domaine réel et les droits délégués restent à qualifier.

Les essais de l’explorateur combinent les critères, vérifient les lectures explicites de groupes et de verrouillages, les indications de délégation, la reprise d’une page par GUID et les limites partagées entre comptes. Un reçu fictif de renommage partiel ouvre la vérification du déplacement seul. Le test confirme que les options désactivées empêchent cette ouverture et que l’annulation retire la proposition. Les données AD et les réponses du contrôleur sont simulées. Les contrôles de Config simulent notamment l’annulation du sélecteur et la conservation de l’aperçu.

Dans Chromium, un essai hors ligne désactive les 131 options. Seule la page des réglages reste accessible. La réactivation rétablit les 31 entrées du menu. Les tests de la console vérifient aussi le retour du champ paquet après réactivation, le refus de préparer une installation directe ou en campagne, et la conservation des noms saisis. Les tests de préférences contrôlent le retrait des raccourcis, le repli sur le mode disponible, l’annulation après refus d’écriture et la restauration des fonctions. Les tests du fichier maître couvrent les préférences dans les formats JSON et ZIP et les mises à jour sur disque. Le diagnostic différencie la présence du groupe Administrateurs locaux, son activation et l’élévation. Les réponses simulées couvrent les profils dédiés et l’effacement des droits WAPT à la déconnexion.

La confirmation AD reste bloquée sans vérification de la cible. Le test d’envoi WAPT impose une saisie pour un seul poste et rejette un nombre erroné dans un lot. Le test de Supervision parcourt la légende des anneaux et le point de courbe associé au clavier. Aucun ordre réel ne part pendant ces tests.

Le menu regroupe 35 vues en 31 entrées. Les contrôles à 510, 780 et 1 280 pixels vérifient le mode actif, le passage par « Par lot » au clavier et le retour à la vue précédente. Le tableau de bord attend sa première ouverture avant d’animer les cinq indicateurs. Les essais couvrent la réduction des mouvements et l’absence de relance au filtrage.

Le détail du widget « Connexion » ouvre les 77 postes hors ligne sur 384. Le test vérifie la recherche locale, Échap, le focus et le passage en barres pour les anneaux incomplets. Un contrôle complémentaire sur 3 000 postes fictifs retrouve les 600 fiches hors ligne à l’ouverture du groupe et conserve ce filtre au retour, avec et sans animations.

Le pont simulé contrôle le clic sur un utilisateur, la clé de la recherche d’annuaire, les observations de session et d’historique, les réponses WMI périmées, incohérentes, refusées ou vides et la préservation des brouillons. Le scénario de lot distingue un poste recevable, deux lignes répétées et un absent. Le retour en correction conserve la saisie.

Les tests Rust couvrent les échéances, les groupes homonymes, la comparaison de fiches partielles, les changements de compte et les constats de dépannage. La préparation vérifie les identités avant ajout. La reprise du rangement dans le navigateur ne transmet aucune écriture à l’ouverture.

## Rapports et comptes

Pont WebView simulé. La connexion entraîne une lecture de la liste, même lorsque la demande vient du bouton des rapports. Les titres sont partagés avec les widgets et retirés à la déconnexion. Tests des titres manquants, des seuils numériques, du refus 403 et de la mise à jour des épingles portables sans écriture de profil. Aucun rapport exécuté pendant ces essais.

Dans l’explorateur, les tests simulent les états d’un utilisateur et d’un poste, une fiche obsolète, une confirmation annulée, un refus et une relecture incohérente. Aucune modification sur un domaine réel. Les droits délégués, les effets de l’écriture conditionnelle et la réplication restent à valider sur un annuaire de recette.

Les scénarios sont dans [le test des rapports](../Tests/test-rapports-demarrage.js) et [le test de l’explorateur](../Tests/test-arbre-ad.js).

## Sites et lieux

- Les [tests du siège commun](../Rust/src/studio/locations/headquarters.rs) vérifient le maintien des autres codes rattachés, le réimport, la priorité des choix directs et les listes vides ou pleines. Le test d’un ancien dossier sans parent vérifie la proposition, les coordonnées de destination et l’absence de double compte. Seul le lieu retenu reçoit un code explicite si le profil utilisait les OU.

- Les [tests du référentiel](../Rust/src/studio/locations.rs) appliquent, déplacent et retirent un lien sur un même relevé. Le tableau, le bandeau et les indices hors carte suivent le code de destination. La restauration retrouve le code et l’origine du relevé initial. Les tests contrôlent aussi les services importés après édition et réimport, les champs exclus de la copie et le refus des indices périmés.
- Dans Chromium, [la vue produite par Rust](../Tests/test-terrain.js) trie les lieux et vérifie les aperçus de duplication et de suppression sur la bonne fiche, puis les annule. Le [tri des huit en-têtes](../Tests/test-tri-lieux.js) est vérifié à la souris et au clavier avec les accents, les nombres, les coordonnées signées et les champs vides.
- Le [parcours de rattachement](../Tests/test-rattachements-vues.js) contrôle les vues, les groupes et les lots sans nouvelle lecture réseau. Il ignore une réponse d’une ancienne révision et bloque les cibles masquées. La [campagne simulée](../Tests/test-campagne.js) conserve les mêmes cibles dans l’ordre prévu si le tri des sites change pendant le recalcul.
- Le [constructeur de recherche](../Rust/src/studio/locations/maps.rs) encode les caractères réservés et refuse les entrées invalides. Le [test de fiche](../Tests/test-google-lieux.js) simule l’ouverture, préserve le brouillon et refuse les coordonnées hors limites. Aucun appel à Google pendant ces essais. L’ouverture du navigateur par défaut et la recherche publique restent à vérifier sur un poste autorisé.

## Supervision et présentations

- [Supervision dans Chromium](../Tests/test-supervision.js) sur 384 postes fictifs. Un filtre retient 77 fiches et ouvre les sept postes en erreur. Pour une épingle par date de contact, les identifiants des 96 postes du jour choisi et des 192 postes avec une date exploitable sont vérifiés. Les autres lignes sont écartées. Un essai complémentaire sur 10 000 postes et 40 widgets passe du parc entier à 2 000 fiches pour un site sur sept largeurs de 600 à 1 920 pixels. Les 40 indicateurs se répartissent sur neuf diapositives et restent présents dans la demande d’export, sans autre lecture d’inventaire. Une recherche qui conserve les 384 postes masque quand même l’historique global.
- [Éditeur 16:9](../Tests/test-presentation.js) au clavier et à la souris. Vérification des dispositions en mode large et compact, de l’annulation, des limites, des pages vides et de la navigation. L’éditeur utilise les données à l’ouverture. Aucun chargement de parc supplémentaire pendant la projection et les cinq demandes d’export.
- [Composition](../Rust/src/prefs/supervision.rs) et [exports Rust](../Rust/src/presentation_export.rs). Les contrôles incluent le refus des conflits de révision, l’exclusion des résultats dans les préférences, l’ordre des indicateurs, le centre des anneaux, les seuils dans le PDF et les références internes des documents.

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

1. Vérifier le marqueur portable et l’absence de fichier maître dans le ZIP extrait. Lancer `WAPTEXT.exe --verifier --outil Pack`. Le signal WebView2 est arrivé en 6 229 ms, lancement du processus compris. Cette sonde laisse le dossier sans fichier maître.
2. Ouvrir `Config/WAPTEXT-Config.exe`. Choisir **Fichiers** pour charger le CSV fictif sans identifiants puis le JSON de préproduction décrit ci-dessus. Le test ne renseigne aucun rattachement à la main.
3. Cliquer sur **Analyser la sélection**, puis utiliser **Exporter le ZIP** et **Créer WAPTEXT-Master.json** dans un dossier vide dont le chemin contient un espace. Vérifier les deux chemins affichés dans **Fichier relu et vérifié**, la présence des fichiers et celle du bouton **Ouvrir le dossier**. L’ouverture de l’Explorateur reste à contrôler manuellement.
4. Comparer les empreintes des deux JSON, celui du ZIP et celui enregistré seul. Elles sont identiques. Vérifier les trois fiches, la latitude 46,5 du site AA, le service 015 de BB, le rattachement de BB à AA et le service de préproduction 007. Le lieu QZ doit garder son alias, sa latitude 46,7 et le service 024. Le motif et les sections brutes de la configuration ne doivent pas apparaître dans les copies. Les chemins d’annuaire doivent rester absents.
5. Ouvrir la console, choisir **Sombre** puis la fermer. Contrôler que le fichier maître apparaît au côté du programme sans export. Relancer la console et importer les deux sources dans **Configuration portable**. Attendre le code BB dans l’aperçu puis cliquer sur **Enregistrer dans ce dossier portable**. Vérifier les trois fiches, les services, les coordonnées, le rattachement et la conservation du thème.
6. Modifier la source comme indiqué ci-dessus. Reprendre le CSV et le fichier de codes dans WAPTEXT Config, puis dans la console. **Dans les deux cas, créer les copies JSON et ZIP avant d’enregistrer dans le dossier.** Vérifier les octets du maître de chaque paire, le lien BB → AA, les services 008 et 026 et les trois sites. Contrôler aussi le fichier de sites inclus dans chaque ZIP. L’empreinte du fichier actif doit rester inchangée après les exports.
7. Enregistrer directement dans la console. Vérifier le nouveau service et le rattachement, puis relancer, choisir **Clair** et fermer la console. Relire le thème et le lien sur disque. Avec `waptext-cli.exe --json --config`, contrôler le mode portable, les trois sites et la préproduction.
8. Rouvrir la console avec `--outil Supervision`, choisir **Essayer la démonstration** puis **Présenter**. Exporter le HTML dans le dossier de test avec le sélecteur natif. Contrôler la présence de la deuxième page, du titre **Postes du parc** et l’absence de script, de noms de postes et d’identifiants de démonstration. Projeter la première diapositive, avancer, contrôler la disponibilité du retour en arrière et revenir à l’éditeur. Comparer les empreintes du profil avant et après cet essai.

## Vérifications complémentaires

Sur un second PC sous Windows 11 x64 et dans un dossier isolé, WebView2 a répondu en 3 195 ms. La console du ZIP a sauvegardé les thèmes, importé deux sources et exporté le JSON et le ZIP avant enregistrement direct. Les 12 widgets et trois diapositives sont restés présents après réouverture. Le contrôle a couvert une préproduction sans parent, un siège ayant déjà un autre lien, la proposition sans saisie et le maintien du premier lien. Le tri par site dans les deux sens, l’ouverture de la fiche, l’option de recherche sans envoi, la duplication annulée, la suppression confirmée et la restauration ont réussi. Les 16 recettes CLI et la projection de démonstration ont abouti.

Sur le même PC, Edge a exécuté huit scénarios avec un pont simulé et la page du ZIP. Le premier vérifie les titres, le renouvellement de la liste depuis le widget, la loupe, le groupe dans Postes et le retour, puis l’effacement à la déconnexion. Le deuxième contrôle la case obligatoire avant déverrouillage d’un utilisateur fictif. Le troisième passe du poste au compte lu par WMI, à la recherche AD et à la préparation du poste. Il désactive les 131 options et vérifie que la préparation d’une installation reste bloquée avant de restaurer les 31 entrées du menu.

Sur ce même PC, Edge a chargé le formulaire LDAP de la console, repris un exemple et ouvert puis refermé les confirmations de retrait et de changement de mot de passe avec un pont simulé. Deux autres simulations préparent une création et une suppression de groupe, contrôlent les confirmations et annulent les opérations. Une erreur de casse dans l’identifiant empêche de valider la suppression. Aucun mot de passe saisi. Dans WAPTEXT Config 1.1.11, « Fichiers » a ouvert deux dialogues Windows successifs sur ce PC. Après analyse des deux sources fictives, les deux fenêtres d’enregistrement ont abouti. Le test a vérifié le chemin de chaque fichier, l’égalité du JSON seul et du JSON inclus dans le ZIP, le rattachement et l’absence de fichier maître créé à la racine du dossier portable. Sur des vues synthétiques, Edge affiche les trois formats du bilan AD, vérifie la sélection, la copie hors connexion et son filtre, l’ajout au compte rendu et la préparation de la collecte avant toute lecture. Un essai complémentaire a conservé la sélection après deux annulations et proposé les deux fichiers compatibles du dossier sans les cocher.

| Environnement | Résultats |
| --- | --- |
| Windows x64, construction | 691 tests Rust réussis, tous programmes confondus. Contrôle de compilation de toutes les cibles. 7 avertissements dans la bibliothèque de test, dont un import inutilisé également signalé dans la bibliothèque de production. |
| Windows x64, adaptateurs | Sept tests Python des horaires, contrôle des cinq points d’entrée de l’adaptateur sur processus simulés, quatre aperçus horaires. Contrôle du marqueur neuf, des JSON v1 à v3, d’une archive antérieure et du refus sans repli. |
| Windows x64, interface | 50 suites JavaScript, dont les parcours Chromium hors ligne, l’enregistrement automatique, les quatre reçus d’export, les filtres par site et les transferts de sélection. Ces parcours utilisent des réponses simulées. |
| macOS | 579 tests de bibliothèque avec le moteur Windows provenant du paquet local vérifié 3.5-3, 62 tests du préparateur et 50 suites JavaScript. Relecture des imports dans les deux ordres, enveloppe et JSON brut, export des sites et comparaison du fichier maître avec celui de l’archive ZIP. Le sélecteur Windows est remplacé par un dossier temporaire dans cet essai. |
| Archive | Vérification indépendante des 34 fichiers du ZIP. Trois exécutables, deux chargeurs WebView2 vérifiés, ressources, licences, marqueur, exemples, 16 recettes et trois rapports. Absence de configuration active et d’installateur. |

## Temps de calcul

Dans la CLI Windows, trois séries de 50 mesures après cinq échauffements sur 2 844 postes fictifs en mémoire. Les couples indiquent la médiane et le 95ᵉ percentile en microsecondes. Le réseau et le rendu de la fenêtre sont exclus. Les relevés complets se trouvent dans `Banc`.

| Opération | Série 1 | Série 2 | Série 3 |
| --- | ---: | ---: | ---: |
| Filtre cumulatif | 878,5 / 938 | 884 / 930 | 887,5 / 1 053 |
| Répartition des sites | 543 / 750 | 487 / 543 | 555,5 / 763 |
| Plan de vagues | 4 484 / 5 013 | 4 417 / 4 667 | 4 437 / 6 776 |

Les 16 recettes ont réussi et `selection.audit` a retrouvé 1 896 fiches prêtes. Le catalogue des commandes a été comparé au fichier de référence.

Sur macOS arm64, le [banc des vues](../Tests/bench-vues.js) a exécuté vingt cycles dans Chromium 159, sur 3 000 postes synthétiques, sans erreur. Les médianes et 95ᵉ percentiles sont de 27,4 et 30,2 ms pour le filtre, 32,5 et 34,8 ms pour la pagination, 33,9 et 35,4 ms pour l’ouverture de fiche. Ces mesures concernent le navigateur hors ligne avec un moteur simulé.

## Limites

Les tests utilisent des postes fictifs. Aucun accès au parc ni déploiement. La signature WAPT, la lecture de la file et des journaux sur un agent réel, le client installé dans un dossier personnalisé, les délégations d’annuaire et les effets d’une campagne restent à vérifier sur un banc adapté. Consulter la [matrice de parité](PARITE.md).


## Deuxième fenêtre à qualifier sur le bureau Windows isolé

La recette native reste à faire. La fonction est désactivée au départ. Utiliser uniquement le profil de test et les données fictives du banc.

1. Vérifier l’absence du bouton au premier lancement et après **Tout activé**. Activer **Deuxième fenêtre** puis vérifier les trois boutons sur les pages concernées.
2. Cocher deux postes fictifs, ouvrir une fiche avec UUID unique et la détacher. Passer à un autre poste dans la console. Contrôler que le tableau Windows conserve la première fiche et que les cases restent cochées.
3. Modifier la version de l’agent dans le jeu fictif et relire le relevé dans la console. Vérifier la mise à jour de la deuxième fenêtre et l’absence de seconde demande réseau. Faire disparaître la fiche ou dupliquer son UUID. Vérifier la fermeture.
4. Détacher le parc puis le journal déjà affiché. Vérifier la présence d’une seule fenêtre secondaire et l’absence de bouton d’écriture. Contrôler le clavier, la liste avec le lecteur d’écran, la réduction, le changement de moniteur et les échelles 100 %, 125 % et 150 %.
5. Contrôler la fermeture lors du masquage, de la déconnexion, d’un changement de compte, de la désactivation de la fonction et de la sortie de WAPTEXT. Après reprise, vérifier qu’aucune fiche ne se rouvre sans demande.

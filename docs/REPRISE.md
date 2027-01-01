# Reprise de WAPTEXT 3.5-30

État du 31 décembre 2026. Repartir de la branche `dev/console-3.5` après vérification de son contenu. Le tag `v3.5-29` reste le point de comparaison de la 3.5-30. La branche principale conserve la référence 3.4-1. Les configurations privées restent hors des sources et des archives publiques. Lire [le relais](../RELAIS-CODEX.md), [la matrice](PARITE.md) et [la recette](RECETTE-WINDOWS.md).

[Reprendre dans Claude Code](../RELAIS-CLAUDE-CODE.md) avec le contexte, les limites et les commandes de recette.

## Vérifier la 3.5-34

- Dans **Explorateur AD → Espace local → Écarts**, vérifier le filtre par responsable, initialement désactivé. Comparer les homonymes, un déplacement entre unités et une ancienne copie sans responsable. Couper la fonction et vérifier le refus dans la page et dans Rust.
- Contrôler les sept cartes indépendamment avec le serveur fictif. Distinguer une valeur nulle, une valeur absente, un refus et une route inconnue. Après une coupure, conserver le dernier résultat daté. Arrêter la lecture groupée entre deux cartes.
- Relire des droits modifiés, refuser la lecture suivante puis comparer la date et le contenu du dernier bilan valide. Changer de session pendant la lecture. Le compte suivant ne doit récupérer aucun résultat du précédent.
- Comparer les rôles reconnus, expirés et inconnus avec les comptes fictifs de la 2.7. Les boutons d’écriture doivent rester absents. Sur le modèle 2.6.1, refuser le retrait du dernier administrateur nominatif sans date d’expiration.
- **Idée 165 bloquée.** Les essais fictifs ne valident pas les écritures sur WAPT 2.7. Une recette autorisée sur un vrai serveur 2.7 de test reste nécessaire pour la conservation des certificats et des rôles, la relecture d’un droit modifié, le refus du retrait du dernier administrateur et la demande puis l’annulation d’une attente WADS. Conserver les restrictions actuelles jusque-là.

## Vérifier la 3.5-33

- Comparer chaque préréglage avec le catalogue des fonctions et ses dépendances dans la page et dans Rust. Vérifier les trois cases livrées éteintes et le refus aussi depuis les raccourcis.
- Comparer les effectifs de **Seuils du parc** avec les lignes obtenues dans **Postes**. Distinguer une source absente d’un résultat vide. Les seuils des widgets restent indépendants.
- Sur des fichiers fictifs, essayer un import avec une ligne invalide, une fusion annulée et un retour en arrière sans copie possible. Dans WebView2, lâcher un fichier hors de la zone doit laisser la console ouverte sur la même vue.
- Contrôler les aperçus d’effacement et la conservation des reçus incertains. Changer de compte pendant une confirmation, annuler puis vérifier le compte et l’aperçu initial.
- Dans le ZIP extrait, ouvrir un guide hors connexion puis vérifier les diagnostics avec le dossier absent ou issu d’une autre version. Comparer les listes de `aide.rs`, du vérificateur de ZIP et du workflow Windows.

## Vérifier la 3.5-32

Le guide [Suivre le parc et préparer une réunion](SUIVRE-ET-PRESENTER.md) distingue l’historique de session, les relevés complets et les résumés par jour.

- Conserver l’ordre des demandes dans les quatre listes de voies. Vérifier en particulier `Summaries` après un raccord de branches.
- Dans `supervision.js` et `prefs/supervision.rs`, réserver le format 2 aux compositions qui en ont besoin. Vérifier les nouveaux indicateurs même sans paramètres facultatifs, les textes, les cartes, les notes et les seuils avancés. Le fichier maître reste au format 3.
- Dans `presentation.js`, vérifier les réserves avant la projection ou l’export. Le parcours de démonstration de `bureau-portable.ps1` doit aussi fonctionner quand le panneau ne s’ouvre pas.

| Comportement à conserver | Test |
| --- | --- |
| Un résumé exclut les identités de postes et les utilisateurs. Une lecture partielle ne remplace pas la dernière référence complète. | `test-chaque-jour.js`, `resumes.rs` |
| Un franchissement est signalé une fois. Les comparaisons signalent un effectif trop différent. La réunion ne passe aucune étape sans demande. | `test-chaque-jour.js` |
| Une lecture incomplète distingue les postes inconnus des paquets absents. Une ouverture de groupe ne coche aucun poste. | `test-conformite.js`, `test-sites-modeles.js` |
| Sélectionner vingt correctifs ne lance aucune installation. Changer de relevé ou couper la fonction efface la sélection. | `test-applications.js` |
| Les nouveaux widgets des modèles imposent le format 2. Un ancien tableau reste lisible. | `test-sites-modeles.js`, `prefs/supervision.rs` |
| Le contrôle tient compte des pages vides, des mesures expirées et des petits effectifs. Les notes restent hors de la projection. | `test-presenter.js`, `test-presentation.js` |
| Une carte ou un export dont la fonction est coupée est refusé. Annuler le choix du fichier ne doit pas ajouter de correspondance anonyme. | `controller.rs`, `test-anonyme.js` |
| Le défilement mural ne relance aucune lecture du parc. | `test-mural.js` |

Sur un poste Windows de recette, vérifier les réglages de conservation et l’effacement après changement de compte, la projection et les fichiers dans les applications destinataires. Examiner en particulier les remarques PowerPoint, les graphiques modifiables, les feuilles Excel par section et les recoupements possibles après anonymisation.

## Vérifier la 3.5-31

Le guide [L’annuaire au quotidien](ANNUAIRE-AU-QUOTIDIEN.md) décrit les parcours. Utiliser uniquement le banc fictif. Exécuter les essais Rust avant les scénarios de la page pour renouveler les vues et le programme du banc.

| Point à contrôler | Essais à rejouer |
| --- | --- |
| La création reprend le bon identifiant, refuse un homonyme remplacé et laisse le compte désactivé. L’annulation et une réponse perdue ne produisent aucun second envoi. | `directory::banc::recette::arrivee`, scénario `arrivee` de `test-recette-ad.js` |
| Un départ indique les données non lues. La réactivation du compte ou le remplacement du groupe empêche la préparation. | `domenia::departure`, `directory::banc::recette::depart`, scénario `depart` |
| Une comparaison relit les groupes choisis. Un lien ignoré ne réapparaît pas si l’écart a disparu. | `directory::banc::recette::alignement`, scénario `aligner` |
| Une sélection relit les GUID et signale les lignes ambiguës, trop longues ou au-delà de la limite. | `test-liste-collee.js`, `directory::banc::recette::liste`, scénario `liste` |
| Une action inverse vérifie la révision. La restauration vise un seul objet et la lecture d’une clé ne la garde pas. | `directory::banc::recette`, modules `inverse`, `corbeille`, `secrets` |

Vérifier aussi les 63 lignes d’autorisations, la lecture seule, les fonctions coupées entre deux étapes, les trois volets au clavier et les listes étroites. Les essais simulés ne qualifient ni les délégations d’un domaine, ni la réplication, ni l’effacement effectif du presse-papiers Windows.

## Vérifier la 3.5-30

Un déploiement se prépare, s’envoie et se suit dans un seul écran. Le guide [Déployer sans surprise](DEPLOYER.md) décrit ce que voit le technicien. Avant toute modification, connaître ces points d’entrée.

- **Trois onglets, un état.** `deploiement.js` réunit `Lots`, `deploiement` et `Operations`. Ces identifiants restent valables dans la console, Ctrl + K et les favoris.
- **Contrôle avant l’envoi.** `preenvoi.js` rassemble les réponses, Rust relit le dépôt à la confirmation. Une demande en attente ne sert qu’une fois.
- **Règle de passage.** Elle se décide dans `Rust/src/passage.rs` seulement. La page affiche le verdict.
- **Campagne gardée.** `Rust/src/admin/campagnes.rs`, chiffrée par le coffre. La reprise ne croit aucune étape sur parole.
- **Retour à la version d’avant.** Deux envois distincts, relus, dans `Rust/src/admin/retour.rs`. WAPT installe toujours la version la plus récente du dépôt.
- **Fonctions coupées.** `switches()` dans `controller.rs` refuse aussi l’envoi, la campagne, WADS et les droits. La page n’est jamais seule à refuser.

| Comportement à conserver | Test |
| --- | --- |
| Un point non lu reste « Inconnu ». Aucun poste n’est retiré de la sélection par le contrôle. | `test-preenvoi.js`, `test-eligibilite.js` |
| Un dépôt changé entre l’aperçu et la confirmation ferme la demande sans rien envoyer. | `test-preenvoi.js`, `test-recette-parc.js` |
| Un poste mis de côté est refusé aussi par Rust, jusqu’à la fin de la session. | `test-preenvoi.js`, `admin::` |
| Une issue inconnue demande une décision et ne se reprend jamais. | `passage::`, `test-campagne.js` |
| Une campagne reprise relit chaque étape et demande une nouvelle confirmation. | `admin::campagnes`, `test-campagne.js` |
| Un poste dont la lecture est incomplète est « Inconnu », jamais « Absent » ni « À jour ». | `queries::repo`, `test-paquet.js` |
| Un retour est refusé si un autre paquet du poste dépend de celui-ci. | `admin::retour`, `test-paquet.js` |
| Une cause d’échec reste « à confirmer » quand le journal ne suffit pas. | `queries::echecs`, `test-echecs.js` |
| Aucun bouton du diagnostic ne vide la file. L’annulation d’une tâche est coupée au départ. | `test-suivi-file.js` |
| Une réponse perdue laisse l’écran en place et ne renvoie rien. | `test-deploiement.js`, `test-recus.js` |
| Une fonction coupée est refusée par Rust. | `les_cases_de_la_boite_a_outils_coupent_leurs_demandes` |

À qualifier sur un serveur WAPT de recette. La liste est à la fin du [guide](DEPLOYER.md#essais-à-faire-sur-un-serveur-de-recette). Sous Windows, vérifier aussi le glisser d’une ligne vers **Lot**, une fenêtre réellement étroite et un lecteur d’écran.

## Vérifier la 3.5-29

Le parc se connaît sans contacter un poste. Le guide [Connaître le parc](CONNAITRE-LE-PARC.md) décrit ce que voit le technicien. Avant toute modification, connaître ces points d’entrée.

- **Relevé étendu.** `Rust/src/queries/extended.rs` fait la lecture et la borne. `etendu.js` garde les mesures jusqu’au prochain relevé. Rien ne part sans un clic.
- **Une seule liste de raccourcis.** `parc.js` définit chaque liste une fois. Postes, Analyse et Supervision la reprennent. En ajouter une demande aussi son nom dans `READY` de `Rust/src/prefs/vues.rs`.
- **Table des fins de support.** Elle est dans le programme et porte sa date. La relire à chaque livraison.
- **Écarts.** `rapprochement.js` décide seul de la famille d’un poste. Un poste n’est dit absent qu’après une lecture entière.
- **Tableau commun.** `tableau.js` sert toutes les listes. Une longue liste de Rust passe par `Rust/src/feuille.rs`, sans page. Un essai Rust qui cherche un nom dans le HTML lit `feuille::sheets(html)`.

| Comportement à conserver | Test |
| --- | --- |
| Une mesure absente vaut « – ». Elle n’est jamais 0, faible ou ancienne. Une date d’usine est absente. | `extended::`, `test-etendu.js` |
| Un raccourci donne le même nombre dans Postes, Analyse et Supervision. | `test-etendu.js`, `test-supervision.js` |
| Une lecture ratée garde les mesures précédentes, avec leur date et la raison. | `test-etendu.js` |
| Une réponse coupée rend les autres postes « inconnus », jamais « sans ce logiciel ». | `software::`, `test-applications.js` |
| Un correctif « non cité » ne prouve pas un manque. | `test-correctifs.js`, `test-applications.js` |
| Une recherche filtrée ou limitée ne prouve pas une absence dans l’annuaire. | `test-rapprochement.js`, `test-ecarts.js`, `test-recette-ad.js` |
| La correction d’un écart s’arrête à la préparation. | `test-ecarts.js`, `test-recette-ad.js` |
| Le dossier de sortie ne supprime rien et ne le propose pas. | `test-dossier.js` |
| Une garantie se relie au numéro de série. Un fichier avec une seule ligne fausse n’est pas importé. | `test-garanties.js` |
| Dans toutes les listes, une donnée absente reste en fin de tri. Copier prend les lignes cochées, sinon les lignes affichées. | `test-tableau.js`, `test-listes.js` |

À qualifier sur un serveur WAPT et un domaine de recette. La liste est à la fin du [guide](CONNAITRE-LE-PARC.md#essais-à-faire-sur-un-serveur-de-recette).

## Vérifier la 3.5-28

La **Boîte à outils** gagne un onglet **Agir sur le poste**. Le [guide](AGIR-SUR-LE-POSTE.md) décrit ce que voit le technicien. Avant toute modification, connaître ces points d’entrée.

- **Un seul panneau.** `Rust/interface/panneau.js` tient la lecture, son heure, l’avertissement, le bouton d’écriture et la place du clavier. Un nouvel outil s’y déclare par `wxPanneau.add`, avec sa fonction désactivable. Il arrive alors dans le clic droit, Ctrl + K et **Intervenir**.
- **Lire ou écrire sur un poste.** `Rust/src/ops.rs` reçoit toutes les actions. `ops/orders.rs` valide une demande d’écriture et rédige sa question. Aucun nom de service, de classe ou de commande ne vient de la page.
- **Demander à WAPT.** `Rust/src/gestures.rs` porte le réveil, la recherche Windows Update et le retrait. `Rust/src/admin/fiche.rs` écrit la copie exigée avant un retrait.
- **Éteint au départ.** `OPTIONAL` dans `Rust/src/prefs.rs` et la même liste dans `features.js`. Une fonction de cette liste ne s’allume que par sa case.
- **Série et annonce.** `serie.js` et `ops/series.rs` font passer dix postes un par un. `depart.js` tient le bandeau des redémarrages annoncés.

| Comportement à conserver | Test |
| --- | --- |
| Une lecture refusée ou partielle vaut « – » ou « Inconnu » et se dit. Elle n’est jamais verte. | `ops::`, `test-poste.js`, `test-outils.js` |
| Changer de poste efface l’écran et écarte la réponse de l’ancien. Une session fermée garde le relevé, marqué périmé. | `test-panneau.js`, `test-coupure.js` |
| Un service n’est touché que si son état n’a pas changé depuis la lecture. Hors de la liste fixe, tout est refusé avant la question. | `ops::services::`, `ops::orders::` |
| Une session se reconnaît par son numéro, sa personne et son heure d’ouverture. Sans heure, aucun bouton. | `ops::sessions::`, `test-poste.js` |
| Seul **Relire le poste** prouve un redémarrage. Un code inattendu garde le doute et **Annuler**. | `ops::shutdown::`, `test-depart.js` |
| La série s’arrête au premier échec et nomme les postes non touchés. Rien ne repart seul. | `ops::series::`, `test-serie.js` |
| Une demande à WAPT part une seule fois. Un doute reste « À vérifier ». | `gestures::`, `test-outils.js` |
| Un retrait demande 90 jours sans contact, une copie récente et le nom recopié. Le serveur est relu. | `admin::fiche::`, `gestures::`, `test-outils.js` |
| Le vidage du cache part de l’inventaire affiché et s’arrête au premier écart. | `ops::cache::`, `test-maintenance.js` |
| Le ping garde ses pertes dans la courbe et dans l’export. Un nom sans fiche unique ne reçoit rien. | `test-ping.js` |
| L’historique ne place pas une ligne sans date et ne dit « vérifié » que pour un geste relu. | `test-historique.js`, `test-chronologie.js` |

À qualifier avec deux postes Windows de recette et un serveur WAPT de recette. La liste détaillée est à la fin du [guide](AGIR-SUR-LE-POSTE.md#essais-à-faire-sur-une-machine-de-recette).

- Sessions, services et extinction à distance, avec un compte administrateur du poste puis sans.
- Approbation du domaine et stratégies appliquées sur un poste joint à un domaine de test.
- Réveil d’un poste éteint, recherche Windows Update et retrait d’une fiche fictive.
- `mstsc.exe` ouvert avec le seul nom du poste.

## Vérifier la 3.5-27

La fiche du poste est refaite, Ctrl + K ouvre un geste sur la bonne cible et un lien rouvre la même fiche chez un collègue. Les guides de la [fiche](FICHE-DU-POSTE.md) et de [Ctrl + K et des liens](RECHERCHE-ET-LIENS.md) décrivent ce que voit le technicien. Avant toute modification, connaître ces points d’entrée.

- **Une seule fiche.** `Rust/interface/fiche.js` tient l’en-tête, les neuf onglets et leurs lectures. `fiche-resume.js` dessine le résumé, l’annuaire et l’historique. `constats.js` décide seul de ce qui cloche, sans toucher à la page.
- **Intervenir.** Le bouton montre la liste de `gestes.js` pour ce poste. Une nouvelle action s’y déclare, elle ne reçoit pas son propre bouton.
- **Notes.** `Rust/src/carnet.rs` garde les notes chiffrées dans le profil Windows, par serveur et par compte. `carnet.js` les affiche. Deux fiches au même UUID n’en montrent aucune.
- **Ctrl + K.** `verbes.js` lit le verbe et le nom, `rapide.js` affiche. Seuls les gestes qui déclarent `words` y répondent. `Rust/src/domenia/finder.rs` cherche le compte ou le groupe.
- **Liens.** `Rust/src/lien.rs` est la seule lecture d’un lien, pour la page, la Console et `--open`. Un lien ne porte ni serveur, ni compte, ni action.
- **Verrouillages.** `Rust/src/domenia/lockouts.rs` relie le journal du contrôleur, le poste appelant et la session relevée par WAPT.

| Comportement à conserver | Test |
| --- | --- |
| Un nom porté par deux fiches n’en ouvre aucune. Un UUID partagé ou invalide ne se copie pas et dit pourquoi. | `test-onglets.js` |
| Une donnée absente vaut « – » ou « inconnu », jamais 0 ni « vérifié ». Une date future se signale. | `test-constats.js`, `test-onglets.js` |
| Relire un onglet garde le filtre, le tri et la place du clavier. Changer de poste écarte les réponses de l’ancien. | `test-onglets.js` |
| La fiche reste affichée après une coupure. Rien ne s’envoie depuis un relevé périmé. | `test-coupure.js`, `test-onglets.js` |
| Une note ne s’écrit qu’avec **Enregistrer**. Deux fenêtres sur la même note : la seconde est refusée. | `carnet::`, `test-carnet.js` |
| Remplacer un poste ne copie rien, ne vise jamais l’ancien et ne remplace pas une sélection en cours | `test-remplacer.js`, `test-remplacement.js` |
| La note pour ticket masque ce qui n’est pas coché, partout dans le texte | `test-note.js`, `test-onglets.js` |
| Ctrl + K ne lit l’annuaire ou le dépôt que sur demande et n’envoie rien. Un nom partagé laisse choisir. | `test-rapide.js`, `test-verbes.js` |
| Réactiver ou déverrouiller depuis Ctrl + K passe par la confirmation. Annuler n’écrit rien. | `test-recette-ad.js`, scénario `recherche` |
| Le poste appelant ne s’ouvre que s’il est unique dans le relevé | `directory::banc::recette::verrouillages`, scénario `verrouillage` |
| Un lien est relu avec les droits de celui qui le colle. Un poste absent, renommé ou en double n’ouvre rien. | `lien::`, `test-liens.js` |

À qualifier sur un PC de recette.

- Journal Sécurité d’un vrai contrôleur, avec puis sans le droit de le lire. Une réponse vide ne doit pas passer pour « aucun verrouillage ».
- `waptext-cli.exe open poste …` depuis une invite, avec WAPTEXT fermé puis ouvert.
- Service, WMI et annuaire réels dans la fiche, avec un poste éteint.
- Fiche complète à 125 % et 150 % sur un petit écran.

## Vérifier la 3.5-26

Postes devient un tableau complet, chaque objet a son clic droit et l’affichage se règle. Le [guide de Postes](POSTES.md) et celui de la [console](CONSOLE.md#clic-droit-partout) décrivent ce que voit le technicien. Avant toute modification, connaître ces points d’entrée.

- **Tableau partagé.** `Rust/interface/tableau.js` dessine, trie, défile et copie. Son `matrix()` donne les mêmes lignes au CSV et à l’impression. `Tests/bench-postes.js` mesure 10 000 postes.
- **Une seule recherche.** `recherche.js` lit le texte. `filtres.js` l’écrit depuis les menus, les pastilles et les filtres de colonne, `criteres.js` depuis les autres écrans. Ne pas ajouter de filtre à côté.
- **Vues enregistrées.** `Rust/src/prefs/vues.rs` les garde dans le profil Windows, jamais dans le fichier portable. `vues.js` les affiche et reprend une fois les filtres du tableau de bord.
- **Gestes.** `gestes.js` déclare chaque geste avec son effet : lecture, modification ou danger. Un geste ouvre un écran ou une confirmation. Il n’envoie jamais.
- **Impression.** `impression.js` est le seul chemin. Une vue y décrit sa feuille.
- **Dates et états.** `formats.js` et `Rust/src/formats.rs` donnent la même forme et les mêmes mots. Une nouvelle date ou un nouvel état passe par eux.

| Comportement à conserver | Test |
| --- | --- |
| Trier, grouper, filtrer ou faire défiler ne coche et ne décoche aucun poste | `test-postes-tableau.js`, `test-postes.js` |
| Chaque pastille donne le nombre de postes que son critère garde, et ce qui reviendrait sans lui | `test-postes-recherche.js` |
| Un champ absent du relevé ne donne aucun nombre. Un poste non mesuré n’entre dans aucun des deux camps. | `test-champs.js` |
| Une vue ne garde ni résultat ni case cochée. Supprimée, elle ne revient pas au lancement. | `prefs::vues`, `test-vues.js`, `test-autosauvegarde.js` |
| Une seule question au lancement : la dernière vue de Postes attend si la reprise de l’écran est proposée | `test-vues.js`, `test-reprise.js` |
| Une adresse ou un compte masqué le reste dans l’aperçu, la copie, le CSV et la feuille | `test-postes-confort.js`, `test-impression.js` |
| Un geste grisé donne sa raison. Une liste qui change pendant que le menu est ouvert n’envoie rien. | `test-menus.js`, `test-gestes.js` |
| La feuille porte son périmètre, sa date et les colonnes absentes. Un total inconnu vaut « – ». | `test-impression.js` |
| Chaque raccourci de la feuille « ? » est rejoué touche par touche | `test-raccourcis.js` |
| Chaque tableau, fenêtre et commande porte un nom. Le curseur revient au bouton d’origine. | `test-clavier.js` |
| Densité, taille et contraste reviennent avant le premier affichage | `test-confort.js` |
| Une date sans année lue autour du 1er janvier garde la bonne année | `formats::` |

À qualifier sur un PC de recette.

- Échelles de 125 % et 150 %, contraste élevé de Windows, taille du texte à 130 % sur un petit écran.
- Narrateur et NVDA sur Postes, l’Explorateur AD et les confirmations.
- Impression réelle : marges, orientation, titre et numéro en bas de page.
- Fluidité de la liste et de l’aperçu avec le relevé complet du parc.

## Vérifier la 3.5-25

La console ne se fige plus pendant une lecture et garde l’écran après une coupure. Le [guide de la console](CONSOLE.md) et celui du [tableau de bord](TABLEAU-DE-BORD.md) décrivent ce que voit le technicien. Avant toute modification, connaître ces cinq points d’entrée.

- **Voies de lecture.** `Rust/src/controller/moteur.rs` range chaque demande numérotée. Trois lectures WAPT, quatre lectures de poste et une lecture d’annuaire avancent ensemble. Écritures, connexion, réglages et boîtes de fichiers restent exclusifs. Les listes fermées sont dans `Rust/src/voies.rs`, `Rust/interface/voies.json` et `const lanes` de `index.html`. Une nouvelle lecture s’ajoute aux trois endroits. Une nouvelle écriture d’annuaire entre dans `CONFIRMATIONS`, sinon elle est refusée.
- **Lecture seule.** `Rust/src/garde.rs` tient la liste de ce qui reste permis. Toute action, opération ou commande absente est refusée, y compris en tâche de fond. `garde.js` porte les mêmes refus et `Rust/src/garde/tests.rs` compare les deux.
- **Confirmation.** `Rust/src/effects.rs` écrit ce qui va se passer, ce qui ne se fera pas et l’état réel de l’envoi. Une nouvelle écriture y déclare son texte et appelle `effects::sending()` juste avant de partir. Sans texte, la confirmation est refusée. Une lecture ne l’appelle jamais.
- **Relevé périmé.** `Rust/src/admin/perime.rs` garde les postes d’une session coupée et refuse d’agir dessus. `garde.rs` range chaque action selon son besoin d’un relevé frais. Une action inconnue attend une nouvelle lecture. `Rust/src/releves.rs` garde le relevé complet, sur accord seulement.
- **Interrupteurs.** Chaque fonction a sa case dans `features.js` et son refus dans Rust avec `Controller::off`. Le nombre de cases se lit dans `wxFeatures.size`, il n’est écrit nulle part ailleurs.

| Comportement à conserver | Test |
| --- | --- |
| Une recherche d’annuaire avance pendant la lecture du parc. La quatrième lecture WAPT attend et le dit. | `controller::moteur::tests` |
| Un résultat arrivé après une déconnexion ou un changement de compte est jeté | `un_resultat_apres_la_deconnexion_est_jete`, `test-lectures.js` |
| Un relevé prêt n’est affiché qu’au moment où il ne gêne ni une saisie ni une confirmation. L’ancienne révision vaut jusque-là. | `un_releve_pret_ne_change_rien_avant_d_etre_affiche`, `test-lectures.js` |
| Une panne pendant une lecture rend la console utilisable. Pendant une écriture, WAPTEXT s’arrête. | `une_panique_`, `seule_une_lecture_peut_echouer_sans_arreter_waptext` |
| La barre et la cloche ne montrent aucun secret et se vident à la déconnexion | `test-barre.js` |
| Masquer la fenêtre passe devant tout, annule la question ouverte et efface les valeurs relues, même arrivées pendant le masquage | `test-masque.js`, `directory::banc::recette::garde` |
| La confirmation expire à la même heure dans la page et dans Rust. « Rien n’a été envoyé » vient toujours de Rust. | `effects::tests`, `directory::banc::recette::pannes`, `test-confirmations.js` |
| Aucune écriture ne part d’un relevé périmé. Une question ouverte avant la coupure n’envoie rien. | `controller::perime`, `admin::perime::tests`, `test-coupure.js` |
| Un poste n’est recoché que s’il est retrouvé sans doute, et seulement sur demande | `test-retour.js` |
| La reprise ne garde ni nom de poste ni compte, et ne lance aucune lecture | `reprise::tests`, `test-reprise.js` |
| Aucun relevé n’est gardé sans accord. Un autre serveur ou un autre compte ne le voit pas. Effacer retire tout. | `releves::tests`, `controller::conserve`, `test-conserve.js` |
| Un nombre et la liste qu’il ouvre donnent le même effectif | `test-criteres.js`, `test-dashboard.js` |
| Une mesure absente de tout le relevé vaut « – », jamais 0. Un relevé partiel, vide ou sans identité sûre ne passe pas pour un parc stable. | `insights::tests`, `test-dashboard.js`, `test-accueil.js` |
| Un widget épinglé garde l’heure de sa lecture et compte sa propre requête | `test-epingle.js` |
| L’âge d’un relevé, d’un widget et d’un graphique se lit au même endroit, `fraicheur.js` | `test-fraicheur.js` |
| La palette accessible sépare les teintes et garde les libellés, à l’écran comme dans les fichiers exportés | `test-couleurs.js`, `presentation_export::tests` |
| Le reçu d’un envoi est écrit avant la première demande. Après une coupure, les mêmes postes attendent une relecture. | `admin::direct::tests`, `test-recus.js` |
| Le journal garde un accord avant l’opération. Un arrêt brutal laisse « Fin inconnue ». Aucun nom n’est exporté. | `studio::book::journal`, `test-journal.js` |
| Le test de lecture d’un serveur n’envoie ni compte, ni cookie, ni enregistrement | `http::cause_tests`, `admin::opening_tests`, `test-connexion-etapes.js` |
| Un écran vide donne sa cause et un geste. Un zéro n’est jamais confondu avec une donnée absente. | `test-ecrans-vides.js` |
| Un bouton grisé explique pourquoi, à la souris et au clavier | `test-boutons-grises.js` |

À qualifier sur un PC de recette, car seuls les types Windows sont vérifiés ailleurs.

- Fermeture réelle pendant plusieurs lectures, puis arrêt brutal pendant un envoi. Au redémarrage, le bandeau doit proposer la relecture.
- Deux fenêtres WAPTEXT ouvertes ensemble. Le masquage de l’une ne protège pas l’autre.
- Icône de la barre des tâches, Ctrl Maj M, Narrateur, presse-papiers et échelles de 125 % et 150 %.
- Trois lectures simultanées avec la même session sur un serveur WAPT de recette, en 2.6.1 puis en 2.7.

**Revenir à la 3.5-24.** Reprendre la copie du fichier portable faite avant la mise à jour. Sans copie, désactiver d’abord la lecture seule et le délai de masquage, puis reprendre la palette standard. La 3.5-24 refuse un fichier portable qui contient ces réglages.

**Revenir plus tard à la 3.5-30.** Elle ouvre un fichier écrit par une version plus récente. `prefs.rs OPTIONS` liste les options d’affichage connues : les autres restent dans le fichier, sans effet. Des tableaux de supervision numérotés 2 ou plus restent intacts et la page le dit. Une nouvelle option s’ajoute à cette liste, un nouveau champ de tableau impose `"version":2`. Les essais sont `une_option_plus_recente_reste_dans_le_fichier_sans_le_faire_refuser` et `supervision_portable_persiste_et_detecte_un_editeur_perime`.

## Vérifier la 3.5-24

- Rejouer les onze contrôles AD avec `cargo test --locked directory::banc::recette` puis `node Tests/test-recette-ad.js`. Le [guide de l’annuaire](ANNUAIRE.md#rejouer-les-onze-contrôles-sur-un-annuaire-fictif) donne les variables et ce que chaque parcours prouve.
- Le banc se trouve dans `Rust/src/directory/banc`. Il remplace les appels WinLDAP et Windows par un annuaire en mémoire, uniquement pendant les tests. Le code exécuté au-dessus est celui de la console. Pour un nouveau défaut, ajouter d’abord l’objet fictif et le refus attendu dans `recette/`, puis corriger.
- Contrôler la lecture ciblée avec `Tests/test-lecture-ad.js`, après avoir produit `Tests/arbre-ad.json` comme pour [le collage](ANNUAIRE.md#rejouer-les-onze-contrôles-sur-un-annuaire-fictif). Le résultat doit disparaître au changement de fiche, de compte, d’unité, de page et de réglage. Il ne doit figurer dans aucune copie ni aucun reçu.
- Pour toute lecture qui paraît vide, vérifier le droit de lecture avant de conclure. Les règles partagées sont dans `Rust/src/directory/field.rs` et `Rust/src/directory/ldap/field.rs`. Un droit indéterminé s’annonce, un droit absent bloque.
- Les identités de la connexion viennent de `tokenGroups` sur RootDSE. Microsoft n’en décrit pas le contenu pour AD DS. Sans **Tout le monde** et **Utilisateurs authentifiés** dans la réponse, la console répond « indéterminé ». À contrôler en premier sur un domaine de recette.
- Garder les défauts du parc corrigés dans cette version. Chacun a été reproduit sur données fictives avant correction.

| Défaut constaté | Comportement à conserver | Test |
| --- | --- | --- |
| Un refus avant l’envoi bloquait toute la vague | Le poste reste différé. Une demande déjà partie puis refusée bloque toujours. | `admin::tests::refusal_` |
| Une erreur relevée après l’envoi restait « acceptée » | La demande passe à **Échec**, sans lever le blocage | `admin::campaign` |
| Un lot interrompu ne disait pas quels postes avaient accepté | **Garder les autres postes** et rappel avant une seconde demande identique | `test-campagne.js`, `test-pilotage.js` |
| L’actualisation automatique effaçait un travail en cours | Lecture reportée avec sa raison dans le pied de page. Une nouvelle page qui garde une saisie écoute `wxAutoRefresh`. La liste collée dans **Interventions** survit à toute nouvelle lecture. | `test-ciblage.js`, `test-campagne.js`, `test-supervision.js`, `test-permissions.js` |
| Un changement de compte vidait le bilan des opérations | Seule une déconnexion volontaire le vide | `controller::tests::only_a_voluntary_logout` |
| La console de commandes contournait une fonction désactivée | Les mêmes réglages valent pour les vues, la console et les appels directs | `controller::tests::console_and_direct_calls` |
| Codes puis lieux ne donnaient pas le même résultat que lieux puis codes | Les deux ordres se rejoignent dans l’aperçu de la même session, que les lieux viennent d’un CSV, d’un export ou d’un fichier maître | `studio::locations`, `settings::pack` |
| Un rattachement retiré revenait à l’import suivant | Un retrait, total ou partiel, est conservé dans **Sites et lieux** comme dans **Configuration portable** | `studio::locations`, `settings::pack` |
| Le siège recevait un code tiré de son nom malgré l’OU de ses postes | Le code lu sur les postes chargés est prioritaire | `settings::pack`, `studio::locations` |
| Un accent, un tiret ou une ligne vide faisait refuser le fichier | Fiches reconnues, lignes vides ignorées, doublon nommé | `studio::locations` |
| Un fichier maître refusé laissait croire que ses restrictions valaient encore | Encadré permanent avec la cause et la marche à suivre. Un fichier seulement illisible ou plus récent est à conserver. | `controller::tests::un_maitre_refuse`, `master::portable::tests`, `test-autosauvegarde.js` |
| Un refus d’écriture passager perdait l’aperçu ou l’import | Aperçu conservé et confirmable de nouveau | `settings::tests`, `studio::locations` |
| Un profil modifié dans une autre fenêtre laissait la session affichée connectée | La session se ferme avec sa cause, quelle que soit l’action. Un profil illisible un instant la laisse ouverte. | `controller::tests::un_profil_`, `test-connexion.js` |
| Une donnée absente du relevé s’affichait à zéro | Un tiret, jamais un faux zéro. Un parc sans audit compte bien zéro audit en erreur et son bilan reste exportable. | `test-dashboard.js`, `test-supervision.js` |
| Un refus d’écriture bloquait le changement de tableau et la projection | Tableau et projection restent consultables pendant la session, avec la cause du refus | `test-supervision.js`, `test-presentation.js` |
| L’exemple « Postes hors ligne » de l’assistant ne trouvait aucun poste | Le texte rendu par WAPT est reconnu comme dans Postes | `test-assistant.js` |
| Un export coupait des lignes sans le dire | Le nombre de lignes affichées et le total figurent sur la page | `presentation_export::tests` |

- WAPTEXT Config compile une partie des sources de la console, dont `studio/locations/{glpi,headquarters,pattern,pesto}.rs`. Après toute modification de ces fichiers, lancer aussi, depuis `Rust`, `cargo test --locked --manifest-path ../Atelier/Cargo.toml --target-dir target/atelier`. Un seul dossier de compilation sert ainsi aux deux applications.
- Pour tester un refus de fichier ou une écriture concurrente, `crate::master::dossier_portable` rejoue un test dans son propre processus, à côté d’un fichier maître fictif. Il ne touche ni au profil ni au dossier de l’utilisateur.

## Vérifier la 3.5-23

- Rejouer les tests de `directory::account_edit`, `directory::leaf`, `domenia::retirement`, `domenia::workspace` et `domenia::desk::census`. Vérifier une révision modifiée, une réponse partielle et une extension absente du schéma.
- Contrôler les départs depuis l’arbre et les fiches avec `test-arbre-ad.js` et `test-selection-ad.js`. Vérifier les réglages, les confirmations et la portée des reçus.
- Sur un domaine de test isolé, vérifier le groupe principal, les groupes avec membres, les droits limités, les contrôleurs et leurs partenaires. Prévoir des objets jetables et des sauvegardes pour les essais de retrait.
- Les limites des deux parcours alors partiels restent dans la [matrice](COUVERTURE-ANNUAIRE.md). Aucun test sur un domaine réel n’est attesté.

## Vérifier la 3.5-22

- Après assemblage, exécuter `node Tests/test-autosauvegarde.js`, `node Tests/test-qualite.js` et `node Tests/test-actions.js` avec les dépendances décrites dans [la reconstruction](../RECONSTRUCTION.txt). Le premier scénario simule un refus de sauvegarde sur chacun des panneaux du tableau de bord.
- Dans Rust, vérifier les modules `queries::software`, `queries::identity`, `domenia::selection`, `domenia::health` et `directory::desk`. Une sauvegarde de travail ne doit jamais réintroduire un compte déjà réservé, ni faire disparaître une reprise plus récente.
- Sur un serveur de recette, contrôler les colonnes de la [lecture des logiciels WAPT](https://www.wapt.fr/fr/doc-2.7/wapt-api.html). Les réponses non vides sans libellé déclenchent un essai réduit puis un diagnostic. Ne publier ni inventaire, ni journal privé.
- Le PC de recette est hors domaine. Les écritures et délégations doivent encore être qualifiées sur un domaine de test isolé.

## Annuaire et supervision

La [matrice de couverture](COUVERTURE-ANNUAIRE.md) distingue 43 parcours acquis, 2 bornés par décision et 2 hors périmètre. Conserver les protections et les confirmations par objet. Le contrôle du code ne vaut pas une recette avec des comptes délégués.

Les deux changements principaux sont les séries et les contrôles de reprise. Lors d’un test de non-régression, vérifier la suspension après réponse incertaine, le refus d’un GUID remplacé, la fermeture sans réutilisation d’un plan et le refus des fonctions désactivées. Côté lecture, vérifier les attributs après filtrage HTML, l’héritage des autorisations, les contrôleurs injoignables et les conflits de vues à l’import.


La 3.5-22 réunit les parcours AD et la branche de la console portable. Les mesures conservées se chargent avec le premier inventaire et à son actualisation. Le chargement lit seulement les agrégats locaux du compte AD actif. Les lectures LDAP restent volontaires. Les identifiants aléatoires des indicateurs empêchent de rattacher une composition portable à la mauvaise mesure sur un autre profil.

- Pour reprendre la couverture, partir de la [matrice des 47 parcours](COUVERTURE-ANNUAIRE.md), puis contrôler les sources et les tests associés.
- Le stockage protégé se trouve dans `Rust/src/directory/desk.rs`. Vérifier sur Windows le premier enregistrement sans dossier, la présence du fichier INI, la conservation par profil et la restauration concurrente. Le test utilise un répertoire temporaire.
- Les [modules de l’espace local](../Rust/src/domenia/desk/) ont chacun leurs contrôles de périmètre. Le [contrat des lots hors ligne](MIGRATION-HORS-LIGNE.md) exclut leur activation comme fiches ou cibles.
- Rejouer les tests Rust avec `WX_FIXTURES` puis les parcours `test-selection-ad.js`, `test-arbre-ad.js`, `test-supervision-ad.js`, `test-supervision.js` et `test-presentation.js`. Les confirmations et les réponses LDAP simulées doivent être complétées sur une unité de recette isolée.

## Carte et grands écrans

La 3.5-19 ajoute les fonds IGN à la demande dans `studio/terrain/raster.rs`. Le rendu local et les repères conservent la même projection. Un client HTTPS distinct reçoit uniquement la couche autorisée et l’emprise arrondie. La WebView n’a aucun accès réseau direct. L’option `mapOnline` désactive les fonds distants. La validation d’un import par la configuration portable ou par les lieux réinitialise la carte, même lors d’un simple changement de coordonnées.

Les tests de géométrie sur grand écran sont dans `test-dashboard.js`, `test-supervision.js` et `test-terrain.js`. La recette du fond distant utilise une image synthétique. Le test du cadrage s’exécute hors ligne. Voir [le guide de la carte](CARTE.md) pour le contrôle en ligne facultatif. Le nombre de fiches à UUID absent ou partagé est calculé dans `queries.rs`. Garder le blocage des détails et l’avertissement dans les présentations.

## Connexion Windows

La 3.5-18 complète le SSO de WAPT Enterprise 2.7.0.19718 quand le certificat client manque. Les scénarios avec certificat signent une demande éphémère au nom exact du compte authentifié et exigent ensuite ce certificat en TLS. Le contrat figure dans [Configuration](CONFIGURATION.md#connexion-windows-avec-wapt-27). Les tests `http::sso_tests` reproduisent les réponses sous HTTPS sur la boucle locale avec un ticket fictif. Valider séparément sur un domaine de recette avec un compte habilité avant généralisation. Les droits d’écriture restent inchangés.

## Reproduire sans serveur

Extraire le ZIP portable Windows x64. À la racine du dossier extrait, dans cmd, lancer ces trois commandes.

~~~text
waptext-cli.exe --demo selection.audit
waptext-cli.exe --demo waves.plan 5 50 sites
waptext-cli.exe --demo --json --stdin < Banc\Recettes\15-vagues-multisites.wx
~~~

La première lecture doit retrouver 1 896 fiches prêtes dans le jeu des 2 844 postes. Pour les sources, suivre [la reconstruction](../RECONSTRUCTION.txt) avant de lancer les tests. Le workflow manuel construit et vérifie le ZIP sur Windows. Renseigner le numéro de cette compilation dans le champ portable_run pour rejouer uniquement la recette sur le bureau Windows du runner. Il ne publie aucune release et ne signe aucun fichier.

## Étapes vérifiables

| Révision | Changement |
| --- | --- |
| `a5ea135` | Référence générique 3.4-1 utilisée pour les mesures |
| `a2954c9` | Sélection partagée, panier, vagues, contrôles Rust, profils, atelier, dépannage, horaires et cartes |
| `7c72983` | Huit rubriques, accès au lot par site, correction du délai monotone, relecture des parcours |
| `d3d0d20` | Suivi des files et des journaux, rapports, catalogue API versionné, assistant de requêtes, contrôle de l’installation individuelle |
| `f3c7616` | Attente de la connexion effective dans la recette et ajout du banc de vingt cycles |
| `968cb24` | Détection du client, packs privés, carte, arbre AD, audits et raccourci WAPTEXT |
| `3f33c17` | Export en un fichier, double import et projection commune, lecture portable par la GUI et la CLI, archive dédiée |
| `2d20f45` | Dossiers uniques du Setup pour les appels simultanés du même processus |
| `4b113ed` | Recette des deux exemples livrés dans la console et priorité des fichiers dans le guide embarqué |
| `b24dd0b` | Enregistrement portable, codes rattachés, groupes périmés, import des noms dans Postes et carte facultative |
| `c694505` | Menu repliable, commandes contextuelles, filtres et indicateurs compacts |
| `73683b1` | Recette de l’archive déjà construite depuis un bureau Windows éphémère |
| `5316e17` | Distribution portable unique, atelier intégré, vérification des exports et ouverture du dossier |
| `f21ffec` | Pilotage des menus accessibles WebView2 et vérification de la persistance du thème |
| `10a9d6a` | Pilotage des dialogues natifs de Config et comparaison des deux exports |
| `6588f3c` | [Recette complète du ZIP](https://github.com/M4D135/WAPTEXT/actions/runs/52477760964), dialogue de Config et écriture après redémarrage |
| `b0dae7f` | Rattachement des codes dès l’import, destination de préproduction facultative et conservation dans le profil portable |
| `200408c` | Réutilisation des fiches de préproduction sans unité de base, maintien du choix lors de l’ajout du CSV, protection des codes liés et test du double import sur Windows |
| `5320b4c` | [Réimport sans parent et contrôle du service modifié](https://github.com/M4D135/WAPTEXT/actions/runs/52483656345) sur le même ZIP après attente de la fin de l’écriture |
| `01abba1` | Récupération du lien du dossier portable avant export JSON et ZIP, dans la console et dans Config, avec contrôle du fichier actif |
| `a81b560` | CSV sans identifiants, communes par nom, première association au siège sans profil, préproduction par motifs techniques et relecture après export |
| `da5ec3a` | Codes de services et de sites par nom, alias et motif sur les lieux importés. Compteur des lieux codés et filtre des fiches à vérifier |
| `86244d8` | Associations manuelles repliées et retrait de l’alerte pour une préproduction distincte du siège |
| `0546a5a` | Lecture des OU enfants des branches de sites avec la session Windows, résolution des codes dans les deux applications, bilan et mode hors ligne |
| `8bbc8e4` | Simulation en format texte, priorité des règles exactes sur les OU et fusion des unités déjà déclarées avec les lieux |
| `3e333c6` | [Supervision](SUPERVISION.md), disposition par tableau, projection 16:9 et cinq formats de bilan |
| `479fc37` | Contrôle d’une seule entrée de supervision dans la rubrique Parc |
| `67f80c6` | Rapprochement des lignes exploitables, historique du parc sans filtre et contrôle du chiffre central des anneaux |
| `fbec8dc` | Comparaisons des seuils lisibles dans le PDF |
| `5628998` | Lieux triables, copie, suppression et restauration, rattachements immédiats et recherche Google Maps sur demande |
| `951d682` | Fiche en pleine largeur sous le lieu choisi, indication du code automatique et maintien du brouillon pendant le tri |
| `48f5a55` | Détection du siège recevant déjà d’autres codes, proposition de réparation pour les anciens dossiers et coordonnées de destination |
| `b944e7e` | Titres après authentification, état des libellés, répertoire partagé et retrait à la déconnexion |
| `7bacb34` | Priorité aux vues déjà demandées, tests de l’épingle portable et dépannage AD sur fiche contrôlée |
| `60cf5ca` | Parc WAPT & AD, relevés par compte et poste, filtres AD, groupes, suivi et aperçu des lots |
| `553c1ab` | Modes Renommage et Maintenance, retour, raccourcis du tableau de bord et détail des widgets |
| `269a67f` | Focus du sélecteur, rendu unique des indicateurs et représentation des données partielles |
| `9797aff` | Légendes et jauges interactives, vues récentes, recherche par mots et animations allégées |
| `7a1fa50` | Fonctionnalités de la console, privilèges Windows et WAPT, validation des opérations sensibles |
| `b3ff2f1` | Six actions WAPT réglables séparément et contrôle des accès aux vues avant tout changement de lot ou de cible |
| `7bc2c7d` | Filtres combinés, groupes imbriqués, événements de verrouillage, relevés, vérification des reçus et sélection Windows de Config |
| `58a442f` | Reprise du seul rangement par double contrôle des identités, indices de délégation et plafond des relevés commun au profil |
| `15d9d0c` | Présentation des compteurs de groupes et de relevés |
| `2900f10` | Ajout et retrait directs, saisie Windows, filtres LDAP bornés et cinq options |
| `817e9a3` | Création et suppression de groupes vides, activité, échéance du mot de passe, responsable, historique individuel et trois options |
| `23f5b92` | Distinction entre refus et interruption Windows, contrôle du GUID dans le résultat de suppression |
| `f7942f4` | Espace local protégé, collecte, assistant LDAP, modifications de fiche et d’unité, séries, diagnostics et présentation |
| `f779433` | Délégation du parent et réservation du reçu lors de l’annulation de création d’une unité |

Consulter la [couverture de l’annuaire](COUVERTURE-ANNUAIRE.md) et la [recette des groupes](ANNUAIRE.md#recette-sur-un-domaine-de-test). Le dernier contrôle couvre les parcours de l’interface 2.1.10 et les 15 familles de son catalogue fonctionnel. Les 993 entrées recensées ne constituent pas 993 essais exécutés. Les sources de référence restent privées.

Pour la recette AD isolée, tester un premier ajout et un dernier retrait depuis les deux fiches, un homonyme, une délégation refusée et la réplication. Vérifier la fermeture de la saisie, le changement avec ancien mot de passe, la réinitialisation avec et sans obligation et le refus par la stratégie. Aucun essai de connexion automatique. Le banc hors domaine ne valide pas les écritures.

Pour la reprise d’une intervention, conserver le reçu de renommage partiel et vérifier les GUID du poste et de l’unité avant d’ouvrir un nouveau plan de déplacement. Le journal est local au profil Windows. Ne jamais le joindre au fichier maître. Pour la sélection Config, tester la fenêtre Windows avec deux fichiers successifs, une annulation et un dossier. Comparer les documents cochés aux sources relues avant export.

Les préférences passent par `SaveStyle`. Tester le rejet de sauvegarde, la réouverture et le maintien de la liste de fonctions dans les packs. La console doit conserver une voie vers les réglages. Vérifier les informations de privilèges en session Windows standard, avec un processus élevé et avec un profil dédié sans délégation établie.

Pour les comptes et les postes, conserver les sources distinctes dans `relationUsers`. Le moteur Rust vérifie le poste et la révision, puis remplace uniquement l’observation WMI. L’index de l’annuaire rapproche les comptes à partir du profil courant. Le passage par **Voir les observations** applique la même règle de transfert que l’explorateur.

Pour les lots, rejouer les tests de `preview`, `prepareHost`, de la révision du parc et des brouillons. Ne jamais relancer un renommage pour vérifier le rangement. La comparaison et les brouillons restent en mémoire. Le journal de suivi exclut comptes, noms de postes et erreurs brutes pour le dépannage AD.

Pour les titres, le pont natif annonce `reportDirectory`. Après `connect`, laisser la priorité à l’action demandée, puis envoyer une seule lecture `reports`. Les droits manquants et les titres individuels absents ou masqués sont deux cas distincts. Contrôler la déconnexion et le changement de compte.

Pour l’annuaire, une demande de fiche ne suffit pas à autoriser une opération. Le contrôleur lie sa confirmation à la cible native et à la révision. Une relecture incertaine exige un contrôle humain. Voir [Dépannage AD](ANNUAIRE.md#dépanner-un-compte).

La version 3.5-10 affichait le lien enregistré tout en comptant les postes à partir de l’ancien site métier. `locations.rs` conserve le code et son origine avant le premier rattachement. Les calculs du bandeau, de l’aperçu, des fiches hors carte et du relevé enrichi repartent de ce code. `controller.rs` retire le référentiel de la réponse avant la WebView et transmet les champs modifiés par indice. Garder la même révision et les mêmes objets dans les vues. Les campagnes conservent leurs cibles. Le code service ne participe pas au rapprochement géographique. Pour un ancien dossier, la destination proposée est confirmée avant enregistrement. La ligne source détaille les postes comptés à destination sans dupliquer les coordonnées dans le fichier. Le rapprochement des deux sources complète aussi un siège unique codé avec des rattachements existants, sauf liste vide explicite ou limite de 32 atteinte.

Pour les recherches externes, conserver l’adresse Google Maps fixe et l’encodage du seul texte saisi. Aucun envoi automatique de lieu, nom de poste, code, coordonnées ou contenu de configuration. Le test Chromium utilise un pont simulé.

La supervision réutilise le périmètre du tableau de bord, les définitions du panorama et le rapprochement des lignes des widgets épinglés. L’éditeur utilise une copie des données du tableau à son ouverture. Conserver la séparation entre les préférences dans `Rust/src/prefs/supervision.rs` et les bilans dans `Rust/src/presentation_export.rs`. Les données détaillées et les cibles des actions ne doivent jamais être enregistrées dans la composition.

La [compilation de la 3.5-9](https://github.com/M4D135/WAPTEXT/actions/runs/52507754794) portait sur `8bbc8e4`. Depuis la 3.5-9, `site_ous.rs` valide les racines, rapproche les noms et exclut la préproduction. Le lecteur Windows partagé dans `directory/ldap/reader.rs` ne demande que les noms des enfants directs pour cette opération. Préserver la limite de domaine, le périmètre de la console et le rejet des réponses partielles. Les tests injectent les réponses. Sur un domaine de recette, vérifier les noms réels, la pagination, les autorisations et le bilan de lecture.

Les lecteurs partagés sont regroupés sous `Rust/src/studio/locations`. Le module `glpi.rs` lit les lieux, `pesto.rs` les codes et `headquarters.rs` rapproche les deux projections. Conserver les tests avec un seul siège, des préfixes concurrents, un code désactivé et des rattachements existants. Un préfixe ne doit jamais classer directement un poste.

Le module `pattern.rs` interprète les jokers sur le libellé complet. Les catalogues de règles restent en mémoire pendant la sélection. Ils ne sont jamais sérialisés. Vérifier les deux ordres, les noms et alias exacts puis proches, les motifs concurrents et les conflits de codes. Un nom proche ne doit jamais faire refuser un fichier accepté sans lui. Ne calculer le bilan que sur les lieux d’un CSV, ou d’un export et d’un fichier maître face à un fichier de codes. Le [cas du guide](CONFIGURATION.md#rattacher-la-préproduction-au-siège) donne deux lieux codés sur trois, avec une fiche de préproduction supplémentaire.

Les vues doivent continuer à utiliser les mêmes panneaux de sélection, de campagne et de suivi. La carte sert les postes et les lots. Les pages de configuration partagent le même sélecteur natif et la validation Rust. Aucune autre version exécutable de WAPTEXT antérieure à 3.4-1 n’a été retrouvée pour la comparaison.

## Livraison

[Compilation Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/53033110691) du code `3d6135d`, relue sur un [bureau Windows](https://github.com/M4D135/WAPTEXT/actions/runs/53037263615). Le seul ZIP de la distribution doit correspondre octet pour octet à celui de cette exécution. Son empreinte SHA-256 est `e3a1010ec9a653292ef58f02717b8c0204ed60e2fa15070cceb737a47b9f3b40`. La 3.5-30 est la dernière version publique.

La console et le préparateur partagent la projection des sources de sites. Rejouer les tests des deux projets pour toute modification de cet import. Conserver les zéros initiaux des services. L’enveloppe de configuration schéma 1 est lue par projection des champs autorisés, sans authentification de son empreinte. Les tests ne doivent utiliser que des données fictives.

Pour les rattachements, contrôler la source directe, son enveloppe et les deux ordres de lecture avec le CSV. Le traitement commun se trouve dans `Rust/src/studio/locations/pesto.rs`. Ne pas déduire une destination du service ou du nom d’un poste particulier. Le choix facultatif s’applique à une préproduction identifiée. La console et Config utilisent `restore_preprod` pour retrouver le lien du même code dans le dossier portable. Vérifier les deux exports avant enregistrement direct, y compris les services actualisés, le refus des conflits et l’absence de données étrangères au lien. Une copie ne modifie pas le fichier actif.

## Suite des contrôles

- Après une modification de la collecte, rejouer les profils d’usage dans la WebView. Vérifier la conservation des plages UTC et le retour aux valeurs enregistrées. Modifier aussi le fichier suivi entre aperçu et confirmation pour vérifier le refus de fusion.

- Rejouer les tests des séries avec une identité remplacée, une sélection filtrée, une annulation et une réponse perdue. Tester les droits du parent et de l’unité créés sur une branche de recette isolée. Vérifier la concurrence avec une autre console.
- Contrôler les copies protégées sur deux profils Windows et deux périmètres, la reprise après interruption, le refus d’un fichier altéré, les seuils de collecte et le retrait par rubrique. Le catalogue et les présentations ne remplacent pas les copies.
- Qualifier les stratégies, les dates de connexion et le diagnostic des contrôleurs sur un domaine de test à plusieurs contrôleurs. La console interroge jusqu’à 16 contrôleurs identifiés par Windows. Les partenaires de réplication restent à qualifier.

- En recette, vérifier l’ouverture des fichiers dans PowerPoint et Excel, la reprise des tableaux enregistrés avec deux comptes de droits différents et le filtrage sur une épingle réelle. Comparer les chiffres affichés, les postes ouverts et le bilan exporté sans actualisation intermédiaire.
- Sur le second banc Windows, ouvrir manuellement **Fichiers** dans WAPTEXT Config, puis vérifier les deux exports et **Ouvrir le dossier**. Le pilote de test a retrouvé les sélecteurs de la console mais pas celui de l’atelier sur ce banc. Les deux parcours ont réussi sur le bureau GitHub.
- Vérifier le client, le serveur par défaut et l’import de widgets sur deux profils Windows distincts en suivant [Configuration](CONFIGURATION.md). Le choix du fichier local signé est limité à la session.
- Vérifier l’arbre avec une branche déléguée, un conteneur et une réponse incomplète. Les scénarios actuels utilisent des données fictives.
- Revoir le fond local avec des lieux extérieurs à la métropole. Le passage vers un lot reste soumis à la révision du relevé.

## Prochain défaut à reproduire

1. Sur un profil de bureau de recette isolé, chronométrer une relance immédiate après fermeture et une relance après libération des processus WebView2. Comparer les temps du signal Init et de la première fenêtre utilisable. Ne pas supprimer un profil existant pour ce test. Poursuivre les mesures de mémoire et d’accessibilité à 125 et 150 %.
2. Sur un serveur de recette identifié avec un client WAPT compatible, comparer les [lectures de file et journaux](SUIVI-REQUETES.md) avec la console officielle pour un seul poste de démonstration. Tester la signature volontaire, le refus, la perte de liaison et le relevé ancien. Mesurer les extraits effectivement conservés après filtrage. Vérifier la liste de rapports pour un compte restreint. Le catalogue de la distribution 2.6.1.17896 reste une référence statique.
3. Vérifier la [reprise d’un pilote](CAMPAGNES.md) après interruption, après expiration du plan et après reconnexion avec le même compte. Conserver un état indéterminé tant que la relecture ne prouve rien. Tester ensuite la résistance des reçus à deux sessions concurrentes.
4. Maintenir le retrait de dépendance en simulation tant que la preuve de révision, le signataire, le journal durable et le retour arrière du paquet hôte ne sont pas validés. Tester les horaires sur une machine jetable avec agent occupé, cycle veille et retrait du paquet avant activation sur un poste.
5. Pour le portage, isoler les décisions encore détenues par les écrans, typer les échanges restants, puis reprendre le raccordement des tâches locales du paquet horaire. Conserver le contrat d’installation de l’agent. La mise en domaine reste exclue.

## Bureau de travail · branche expérimentale

[Menus, inventaire et répartition des onglets](BUREAU.md). Les vues partagent la sélection et les contrôles de la console. Une seule fenêtre Windows secondaire en lecture seule reste disponible.

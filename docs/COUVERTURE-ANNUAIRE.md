# Couverture de l’annuaire dans WAPTEXT 3.5-21

Pour une intervention courante, partez de **Explorateur AD**, ouvrez une fiche et vérifiez ses groupes avant de rejoindre **Postes**. Pour conserver une copie hors connexion ou comparer deux constats, utilisez **Espace local**. Les principaux écarts concernent l’édition des attributs techniques, les droits effectifs, les stratégies appliquées et la réplication des copies entre consoles.

Le [guide de l’annuaire](ANNUAIRE.md) décrit les commandes. Cette comparaison complète la [matrice générale](PARITE.md) pour WAPTEXT 3.5-21. Elle s’appuie sur l’interface de référence **2.1.10**, son catalogue fonctionnel et sa documentation des écritures.

Sur les 167 modules de pages de la référence, 152 ont la même empreinte que dans la version 2.0.8 examinée auparavant. Les 15 modules modifiés ont été revus. La colonne **Référence** indique les modules concernés ou les identifiants du catalogue. La mention **Écritures** signale une opération décrite dans la documentation technique. Sa présence dans cette documentation ne garantit pas qu’une commande soit accessible dans chaque interface. Les règles signalées comme non raccordées ne sont pas comptées comme des parcours opérationnels.

Sur les **47 parcours** examinés, **29 sont acquis, 16 partiels, 0 manquant et 2 hors périmètre**. Les 38 parcours partiels de la version précédente ont été réexaminés. Vingt-deux couvrent maintenant le besoin indiqué. La qualification porte sur les fonctions disponibles, sans attester une recette sur un domaine réel.

**Acquis** désigne un parcours couvert dans les limites du besoin nommé. **Partiel** indique un écart fonctionnel explicite. **Manquant** signifie qu’aucun équivalent n’a été identifié. **Hors périmètre** signale une exclusion explicite. Ce bilan de code ne constitue ni une recette sur un domaine réel ni un pourcentage d’avancement.

## Ce qui change en 3.5-21

Les 22 parcours qui passent de partiel à acquis se répartissent en quatre ensembles.

- **Recherche et partage** · Périmètres par écran, synthèse de sélection, comparaison de copies, aperçu LDAP, bibliothèque suivie et distribution des réglages.
- **Comptes** · Comptes à traiter, brouillon de fiche, dernière connexion, verrouillages, réinitialisation, règles du générateur et séries de comptes.
- **Groupes** · Explication du lien, comparaison de deux comptes, séries d’appartenances et lecture des délégations.
- **Parc** · Déclarations d’affectation, postes candidats, campagnes de relevés, supervision et fraîcheur des mesures.

Consulter les guides des [comptes](COMPTES-AD.md), des [groupes et autorisations](APPARTENANCES-AD.md) et des [copies et campagnes](COPIES-AD.md). La colonne des limites précise les différences restantes avant retrait d’un outil d’administration existant.

## Ce qui change en 3.5-20

Trois parcours passent de **partiel** à **acquis** dans le périmètre indiqué. La recherche exacte accepte le DN, les vues par type sont nommées et restaurables, et le dossier d’assistance intègre plusieurs suivis avec une bibliothèque de procédures guidées. Les compteurs distinguent la couverture fonctionnelle de la [recette sur domaine de test](ANNUAIRE.md#recette-sur-un-domaine-de-test).

Les autres progrès concernent le recensement avec reprise, les sauvegardes locales, la comparaison d’index, le partage manuel de filtres et les tableaux de bord mixtes. Les limites de portée et d’actualisation restent indiquées ci-dessous.

## Ce qui change en 3.5-16

| Besoin | En 3.5-15 | En 3.5-16 |
| --- | --- | --- |
| Vérifier une appartenance | Comparaison des groupes directs et consultation séparée des chemins imbriqués. | Explication d’un lien précis et nouvelle comparaison par identité, avec groupe principal et privilèges reconnus lorsqu’ils sont vérifiables. |
| Comprendre un verrouillage | Relevé limité à 24 heures sur le contrôleur de session. | Quatre périodes, source indiquée et priorité au PDC. Dernière connexion et état des contrôleurs sur demande. |
| Préparer une intervention | Fiche en lecture et quelques écritures individuelles. | Indications par champ, rappel des droits, édition ciblée, création d’une sous-unité et déplacement d’un utilisateur. |
| Traiter plusieurs comptes | Dépannage d’un compte à la fois. | Sélection par identité et série de réactivations ou déverrouillages avec confirmation de chaque cible. |
| Travailler hors connexion | Recherches, fiches et reçus mémorisés. | Copies locales, collecte avec reprise, affectations déclarées et dossier d’assistance. |
| Préparer une recherche | Exemples et filtre LDAP saisi dans l’éditeur. | Assistant visuel, modèles locaux versionnés et recherche exacte par GUID ou SID. |

La gestion des groupes métier reste disponible depuis la 3.5-15. Les contrôles de [création et de suppression](../Rust/src/directory/ldap/group_lifecycle.rs) portent sur le groupe et ses liens détectables. Un groupe vide peut toujours porter des autorisations sur des ressources. **Recréer son nom ne restaure pas son identité de sécurité.**

## Rechercher, relire et comparer

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Choisir une unité et parcourir ses enfants | Acquis | Arbre des unités et conteneurs, chemin complet, clavier, épingles de session, lecture par niveau et recherche dans les descendants. | `rechercher/tree-memory.js`, `rechercher/results.js` |
| Définir une unité de travail par défaut | Acquis | Unité de l’explorateur relue au démarrage sur demande. Préférences distinctes pour les objets déjà lus, les alertes hors connexion et le recensement. Sélectionnez la racine pour retirer un choix. Les recherches et widgets enregistrés gardent leur portée. | PAR-047 à 048, RCH-005, `accueil/ou-picker.js` |
| Retrouver directement un objet | Acquis | Nom, compte, préfixe et DNS. En mode exact, saisissez un GUID avec `guid:`, un SID avec `sid:` ou un DN complet avec ou sans `dn:`. L’objet doit relever du type et de la branche choisis. Le contrôle des descendants suit l’option des sous-unités. | `fiche/empty.js`, `rechercher/bar.js` |
| Reprendre une recherche | Acquis | Critères mémorisés, relecture de l’unité puis retour à la page repérée par GUID. Les filtres locaux s’appliquent aux lignes reçues. | `rechercher/history.js`, `rechercher/library.js` |
| Choisir les résultats à conserver | Acquis | Jusqu’à 100 identités par GUID. Le bilan pour ticket couvre aussi les objets cochés hors filtre. L’état des comptes, l’activité et les rapprochements WAPT sont calculés localement. Export de la sélection ou des résultats visibles. | RCH-060, 097 et 126, TRV-149, `rechercher/results.js`, `rechercher/query-selection.js` |
| Préparer des vues de recherche réutilisables | Acquis | Jusqu’à 20 vues de colonnes nommées par type, rappel local, contrôle de concurrence et restauration de la dernière suppression pour chaque type. | RCH-053, 054, 134 et 136, `rechercher/library.js` |
| Examiner les écarts entre deux lectures | Acquis | Comparaison de deux copies au choix, écarts par champ, alertes sur les périmètres et les identités réutilisées. Un objet absent d’une copie peut encore exister. Les jours écoulés seuls ne modifient pas une fiche. | `rechercher/reconcile.js`, `synchro/snapshots.js` |
| Travailler hors connexion sur un index d’annuaire | Partiel | Trois copies locales de 2 000 objets maximum. Recensement avec reprise jusqu’à 64 unités. Relecture incrémentielle par unité après recensement et contrôle des changements. [Lots hors ligne](MIGRATION-HORS-LIGNE.md) isolés. Pas de réplication automatique entre consoles. | `synchro/data.js`, `synchro/run.js`, `synchro/park.js` |
| Conserver et entretenir une copie locale du parc | Partiel | Sauvegarde manuelle et automatique facultative à la première écriture admissible de la journée UTC. Jusqu’à 30 sauvegardes par compte et périmètre, avec protection avant restauration. Aucune sauvegarde planifiée lorsque la console est fermée. | PAR-010 à 029, PAR-031 à 036, `parametres/donnees.js` |
| Écrire puis rejouer un filtre LDAP | Acquis | Assistant de huit conditions et filtre LDAP validé côté natif. **Comparer avant lecture** rapproche l’expression, le type, l’unité et la récursivité du résultat précédent, sans interroger le serveur. L’exécution reste volontaire. | `requetes/compose.js`, `requetes/ldap-editor.js` |
| Partager et versionner les requêtes d’annuaire | Acquis | Historique local de 40 versions, partage unitaire et bibliothèque JSON. Un fichier choisi peut être suivi à chaque ouverture de l’onglet pendant la session. Comparaison avant fusion et refus si le fichier ou l’espace local change. Les conflits à version égale conservent le filtre local. Pas de publication automatique. | `requetes/library.js`, `requetes/share.js`, `requetes/preview.js` |
| Explorer le schéma et exécuter des expressions arbitraires | Hors périmètre | Le catalogue de classes, l’analyse des index et les requêtes libres LDAP et WMI sont exclus du périmètre publié. | `schema/catalog.js`, `schema/workbench.js`, `requetes/wmi.js` |

Sources WAPTEXT – [recherche par identifiant](../Rust/src/directory/browse/identifiers.rs), [validation des filtres](../Rust/src/directory/browse/filter.rs), [assistant de recherche](../Rust/interface/ad-desk.js), [stockage local](../Rust/src/directory/desk.rs), [tests de lecture](../Rust/src/directory/browse/tests.rs) et [parcours de l’arbre](../Tests/test-arbre-ad.js).

## Lire et dépanner un compte

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Examiner les comptes à traiter | Acquis | Six alertes sur les résultats ou la copie, périmètres séparés et relecture volontaire de l’unité des alertes. Le contrôle écarte les lectures incomplètes, les identités ambiguës et les branches remplacées. Jusqu’à 2 000 comptes par relevé. Pas de surveillance permanente du domaine. | `comptes/gestion.js`, `comptes/scope.js` |
| Vérifier et corriger une fiche | Acquis | Correction unitaire ou brouillon multichamp. L’aperçu vérifie la même révision initiale. Chaque champ est confirmé puis relu séparément. Une série interrompue peut avoir appliqué les premiers champs. | FIC-007, FIC-009 à 011, `fiche/general.js` |
| Consulter et éditer des attributs techniques | Partiel | Fiche technique avec valeurs lisibles, longueurs et indices de délégation. Édition réservée aux attributs autorisés. Aucune écriture brute binaire ou multivaluée. | FIC-001 et 002, `fiche/attributes.js`, Écritures |
| Déverrouiller un utilisateur ou réactiver un compte | Acquis | Déverrouillage d’un utilisateur et réactivation d’un utilisateur ou d’un ordinateur, selon l’état relu. | `fiche/account.js`, `comptes/detail.js` |
| Vérifier la dernière connexion sur le domaine | Acquis | Date la plus récente observée sur les contrôleurs identifiés par Windows, jusqu’à 16 sources, avec vérification d’identité et indication des lectures manquantes. La date peut rester inconnue. | FIC-041 et 042, `fiche/account.js` |
| Comprendre les verrouillages successifs | Acquis | Rapprochement de 20 verrouillages et de 100 échecs Kerberos au plus sur le même contrôleur et le même compte. Fenêtre de cinq minutes, période de 1 à 30 jours. Un rapprochement temporel ne suffit pas à établir la cause. | FIC-040 et 045, `comptes/lockouts.js` |
| Changer ou réinitialiser un mot de passe | Acquis | Saisie native, changement obligatoire facultatif à la réinitialisation et proposition de déverrouillage après vérification de la fiche. Le déverrouillage garde sa confirmation indépendante. | `fiche/account.js`, `comptes/detail.js` |
| Définir les règles de génération de mots de passe | Acquis | Générateur dans le dialogue Windows, de 16 à 64 caractères. Mémorisation facultative de la longueur et du choix des symboles. Indice local de composition, sans conservation de la valeur générée. | `comptes/rules.js` |
| Régler les options d’un compte | Partiel | Désactivation, échéance et changement obligatoire disponibles par fiche ou série. Les autres options avancées de sécurité restent en dehors de l’éditeur. | FIC-013 et 015 à 017, `fiche/account.js`, Écritures |
| Traiter plusieurs comptes | Acquis | Séries guidées de réactivation, déverrouillage, désactivation, échéance et changement obligatoire. Relecture par cible, confirmation individuelle, arrêt, bilan et reprise des comptes non envoyés. | `comptes/batch.js` |

Sources WAPTEXT – [profils de connexion](../Rust/src/directory/accounts.rs), [édition des comptes](../Rust/src/directory/account_edit.rs), [verrouillages et dernières connexions](../Rust/src/directory/lockouts.rs), [mots de passe](../Rust/src/directory/password.rs) et [générateur Windows](../Rust/src/directory/password/generator.rs).

## Gérer les appartenances et les objets

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Lire les appartenances dans les deux sens | Partiel | Lecture directe et indirecte, avec groupe principal vérifié depuis le compte ou pour un compte demandé depuis le groupe. La vue descendante ne recense pas tous les comptes dont le groupe est principal. | `fiche/groups.js`, `fiche/members.js` |
| Expliquer le lien entre un compte et un groupe précis | Acquis | Explication depuis l’une ou l’autre fiche. Distinction du groupe principal, du lien direct et du chemin indirect. Vérification transitive indépendante du chemin observé hors groupe principal. Un refus laisse le résultat indéterminé. | FIC-021 et 027, AUD-013, `fiche/groups.js` |
| Repérer les groupes à privilèges et le groupe principal | Partiel | Groupe principal vérifié par SID et marqueurs de groupes sensibles reconnus. Une analyse exhaustive des privilèges indirects et délégués reste à faire. | FIC-005 et 026, TRV-195, `relations/compare.js` |
| Comparer deux comptes | Acquis | Comparaison des groupes, des chemins observés et du groupe principal. Les deux parcours indiquent leurs étapes communes et les données manquantes. Un chemin court par groupe et par compte, jusqu’à six niveaux. Les chemins alternatifs et les droits effectifs ne sont pas calculés. | `relations/compare.js`, `relations/graph.js` |
| Ajouter ou retirer des membres | Acquis | Préparation de 25 liens au plus, contrôle des deux identités et de la délégation, confirmation par lien et suivi exportable. Une réponse incertaine arrête la série. | `fiche/groups.js`, `fiche/members.js`, Écritures |
| Créer une unité d’organisation | Partiel | Création d’une unité vide. Option exigeant un refus explicite de suppression d’enfants sur le parent. Vérification après création et avertissement si la protection est incomplète. Les ACL restent inchangées. | FIC-020, `fiche/members.js`, Écritures |
| Déplacer un objet | Partiel | Rangement des postes et déplacement d’un utilisateur avec changement facultatif du nom commun dans la même opération. Destination limitée aux unités gérées chargées et contrôlées. | FIC-018, Écritures |
| Supprimer un objet autre qu’un groupe | Partiel | Diagnostic préalable d’un compte ou d’une unité et export privé des dépendances. L’annulation d’une OU reste limitée à une création vérifiée, vide, inchangée et datant de moins de deux heures. Aucune suppression générale. | FIC-008, Écritures |

Vérifications disponibles dans [les appartenances](../Rust/src/directory/membership.rs), [les contrôles de protection](../Rust/src/directory/ldap/membership.rs), [les chemins imbriqués](../Rust/src/directory/browse/nested.rs), [la suppression de groupe](../Rust/src/directory/ldap/group_lifecycle.rs) et [l’annulation d’une création d’unité](../Rust/src/directory/ou_undo.rs).

## Contrôler les droits et la santé de l’annuaire

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Déterminer le compte et l’accès requis | Partiel | Prérequis de compte, droit et transport par opération. Indices de délégation sur la fiche. Pas de test automatique de tous les ports et services. | CPT-010, CPT-019 et 020, `comptes/droits.js` |
| Lire les délégations sur un objet | Acquis | Lecture volontaire sur une fiche relue. Propriétaire par SID, héritage, autorisations et refus agrégés, droits de lecture et d’écriture des propriétés. Aucun calcul des droits effectifs d’une personne. | AUD-014, 015 et 021, `fiche/rights.js` |
| Expliquer les stratégies applicables | Partiel | Stratégie de mot de passe, liens directs, remontée de six unités au plus et prise en compte du blocage d’héritage. Le résultat de stratégie réellement appliqué au poste reste à vérifier. | AUD-011, 016 et 017, `audit/object.js` |
| Vérifier la santé des contrôleurs | Partiel | Synchronisation, catalogue, écart d’horloge et durée par contrôleur découvert dans le domaine, jusqu’à 16 sources. Les partenaires de réplication et les services Windows ne sont pas contrôlés. | AUD-004 à 007, `audit/controllers.js` |
| Examiner l’historique individuel et les anomalies d’identité | Partiel | Rapprochement entre copies par GUID, comptes ou chemins réutilisés, changements et historique borné par identité. Le contrôle porte sur les objets conservés et les lectures de la session. | `fiche/history.js`, `audit/identities.js` |

Sources WAPTEXT – [guide des droits](ANNUAIRE.md), [champs visibles sur la fiche](../Rust/src/directory/browse/result.rs), [lecture de la stratégie](../Rust/src/directory/ldap/policy.rs), [état des contrôleurs](../Rust/src/directory/lockouts/health.rs) et [contrôle des permissions](../Tests/test-permissions.js).

## Du compte au poste et au suivi

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Retrouver les machines d’un utilisateur | Acquis | Liens entre comptes et observations WAPT, distinction du dernier compte connu, contrôle des ambiguïtés et retour à la sélection dans Postes. Une observation ne garantit pas une session active. | `fiche/relations.js`, `relations/subject.js` |
| Déclarer une affectation entre une personne et un poste | Acquis | Déclaration, retrait réversible et arbitrage par poste. Fusion entre consoles par fichier privé de GUID après résolution des deux fiches locales. Jusqu’à 100 postes par saisie et 500 par profil. Les suppressions ne se propagent pas. | REL-001 à 016 et 032 à 043, `relations/panels.js` |
| Rechercher des machines quand les observations manquent | Acquis | Recherche de candidats par compte, observation, affectation passée et unité. Un indice permet d’étendre la recherche dans les copies. Les candidats sont à confirmer. | REL-019 à 031, `relations/subject.js` |
| Diagnostiquer un poste | Partiel | Inventaire WAPT, WMI et DMI, bilan Windows volontaire et chronologie des données disponibles sur le poste rapproché. Les relevés ne fournissent pas un historique matériel exhaustif. | `poste/inventory.js`, `poste/diagnostic.js`, `poste/readings.js` |
| Piloter une campagne de relevés par unité | Acquis | Six campagnes nommées au plus dans la limite de 4 Mio du profil. Périmètres figés, reprise des éléments manquants et relecture des mesures périmées, suppression confirmée. Une campagne sélectionnée à la fois, sans lectures distantes parallèles. | TRV-109 et 249, OPE-027 à 029, `rechercher/survey-progress.js`, `operations/runs.js` |
| Constituer un dossier d’assistance | Acquis | Procédures guidées versionnées, jusqu’à dix suivis avec étapes, notes, comparaison datée sur une même identité et compte rendu réutilisable. Les constats incomplets sont signalés. Les commandes AD restent indépendantes du modèle de procédure. | `assistance/workshop.js`, `assistance/recipes.js`, `assistance/documents.js` |
| Superviser les résultats | Acquis | [Supervision](SUPERVISION.md) charge les mesures avec le parc. Recalcul des sondes en mémoire et actualisation des widgets expirés sur place, avec contrôle facultatif toutes les cinq minutes dans la vue ouverte. | `accueil/personal-probes.js`, `accueil/refresh.js`, `requetes/board-widgets.js`, `board-transfer.js` |
| Régler la fraîcheur des collectes | Acquis | Trois profils modifiables, durées par type d’objet de 5 minutes à 7 jours, tailles et plages UTC par famille. Les widgets et sondes existants conservent leur validité propre. Les lectures restent séquentielles. | PAR-038 à 041, `parametres/collecte.js` |
| Reprendre une intervention interrompue | Partiel | Reçus locaux, relecture d’identité et visa manuel. Reprise dans la fenêtre des comptes non envoyés après arrêt volontaire. Aucun rejeu automatique ou retour arrière général. | OPE-009 et 010, OPE-022 à 026, `operations/receipts.js` |
| Expliquer un ralentissement | Partiel | Mesures par famille et opération, échecs, lectures partielles, médiane, 95ᵉ percentile, maximum et seuil de lenteur réglable. Les volumes réseau et l’ensemble des opérations de l’interface ne sont pas mesurés. | OPE-030 à 036, `operations/stats.js` |
| Distribuer les réglages | Acquis | Transfert JSON des versions actives des filtres, vues nommées et cadences, avec aperçu et gestion des conflits. Les données de travail restent locales. Le fichier maître portable demeure indépendant. | `parametres/configuration-distribuable.js`, `parametres/preferences.js` |
| Joindre une machine au domaine | Hors périmètre | Le renommage et le rangement d’un poste déjà géré ne réalisent aucune jonction. | Choix de périmètre du projet |

Sources WAPTEXT pour ces parcours – [relations entre comptes et postes](../Tests/test-relations.js), [diagnostic Windows](../Rust/src/ops/diagnostic.rs), [supervision](SUPERVISION.md), [reprise](../Rust/src/directory/recovery.rs), [journal](../Rust/src/directory/journal.rs) et [configuration portable](CONFIGURATION.md).

## Priorités de remplacement

1. Contrôler les délégations, l’héritage des stratégies et les lectures partielles sur une unité de recette isolée.
2. Étendre les opérations en série en conservant une validation indépendante de chaque cible et la distinction entre refus et résultat incertain.
3. Évaluer une réplication protégée des index et le suivi des suppressions. Le transfert actuel des affectations reste volontaire et réversible.

## Vérifications avant remplacement

1. Sur une unité de recette isolée, comparer les résultats d’un compte en lecture seule et d’un compte délégué. Vérifier les dates inconnues, les échéances du compte et du mot de passe ainsi que les attributs masqués.
2. Créer un groupe d’essai vide, relire sa portée et son identité, ajouter un membre de test puis vérifier le refus de suppression. Après retrait, vérifier l’annulation de la confirmation et la relecture du groupe avant toute suppression autorisée.
3. Contrôler une modification concurrente et une réponse incertaine. Reprendre par le reçu sans rejouer l’écriture. Vérifier qu’aucune fiche personnelle ne figure dans une copie portable.
4. Tester avec deux contrôleurs distincts puis une seule source disponible. Vérifier la période choisie, les lectures indisponibles, les valeurs inconnues et l’absence de conclusion sur les contrôleurs non interrogés.
5. Contrôler une série interrompue, la reprise d’une collecte et la restauration d’une copie locale. Vérifier qu’aucune lecture en cache ne remplace la relecture préalable à une écriture.
6. Dans une unité de test jetable, vérifier que l’annulation est refusée après modification, ajout d’un enfant, changement de compte ou expiration du délai. Ouvrir les trois formats du bilan et vérifier que les totaux suivent le filtre sans afficher les identités.
7. Rejouer les parcours reliant utilisateur, groupe et poste avec des homonymes, un relevé incomplet et une observation ancienne. Conserver les limites rencontrées dans la [recette Windows](RECETTE-WINDOWS.md).

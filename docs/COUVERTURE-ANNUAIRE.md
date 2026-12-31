# Couverture de l’annuaire dans WAPTEXT 3.5-28

Pour une intervention courante, partez de **Explorateur AD**, ouvrez une fiche et vérifiez ses groupes avant de rejoindre **Postes**. Pour conserver une copie hors connexion ou comparer deux constats, utilisez **Espace local**. La console encadre les écritures techniques et les options de compte. Les droits affichés sont des prérequis. Les résultats de stratégies se comparent à un constat fourni et le rapprochement de deux copies se lance manuellement, sans réplication automatique.

Le [guide de l’annuaire](ANNUAIRE.md) décrit les commandes. Cette comparaison complète la [matrice générale](PARITE.md) pour WAPTEXT 3.5-28. Elle s’appuie sur l’interface de référence **2.1.10**, son catalogue fonctionnel et sa documentation des écritures.

Sur les 167 modules de pages de la référence, 152 ont la même empreinte que dans la version 2.0.8 examinée auparavant. Les 15 modules modifiés ont été revus. La colonne **Référence** indique les modules concernés ou les identifiants du catalogue. La mention **Écritures** signale une opération décrite dans la documentation technique. Sa présence dans cette documentation ne garantit pas qu’une commande soit accessible dans chaque interface. Les règles signalées comme non raccordées ne sont pas comptées comme des parcours opérationnels.

Sur les **47 parcours** examinés, **43 sont acquis, 2 bornés, 0 partiel, 0 manquant et 2 hors périmètre**. Les deux parcours bornés étaient partiels en 3.5-23. La [décision sur ces deux lignes](#décision-sur-les-deux-derniers-écarts) détaille ce qui a été ajouté, ce qui reste volontairement refusé et ce qui reste à prouver. Le classement porte sur les fonctions accessibles et leurs garde-fous. Les écritures et délégations restent à vérifier en domaine de recette.

**Acquis** désigne un parcours couvert dans les limites du besoin nommé. **Borné** signale un parcours utilisable dont une partie est refusée par décision. Un autre outil reste nécessaire pour cette partie. **Partiel** indique un écart fonctionnel explicite. **Manquant** signifie qu’aucun équivalent n’a été identifié. **Hors périmètre** signale une exclusion explicite. Ce bilan de code ne constitue ni une recette sur un domaine réel ni un pourcentage d’avancement.

## Ce qui change en 3.5-24

| Parcours réexaminé | Ce qui change pour le technicien | Comment le vérifier |
| --- | --- | --- |
| Attributs techniques | Relire l’un des 18 champs sans rien saisir. La réponse distingue valeur absente, valeur non accessible et champ absent du schéma. | [Lecture ciblée](COMPTES-AD.md#relire-un-champ-technique-sans-le-modifier), parcours `attributs` |
| Options de compte | Voir d’un coup d’œil quelle action est possible, suspendue ou indisponible, avec sa cause. Chaque renforcement affiche son propre effet. | [Actions possibles](COMPTES-AD.md#savoir-quelles-actions-sont-possibles), parcours `options` |
| Appartenances | Une liste masquée à votre compte n’est plus présentée comme vide. L’ajout d’un premier membre et la lecture imbriquée complète fonctionnent. | [Liste vide ou masquée](APPARTENANCES-AD.md#distinguer-une-liste-vide-dune-liste-masquée), parcours `appartenances` |
| Retrait et déplacement | Un groupe dont les membres sont illisibles ne peut plus être supprimé ou déplacé comme s’il était vide. | Parcours `retrait` et `deplacement` |
| Création d’unité | La rue est enregistrée dans l’attribut prévu pour une unité. Elle était refusée avec l’ancien attribut. | Parcours `creation` |
| Index hors connexion | L’avertissement d’un relevé incompatible apparaît sans déplier la rubrique. | Parcours `index` |

Les onze contrôles de la 3.5-23 se [rejouent désormais sur un annuaire fictif](ANNUAIRE.md#rejouer-les-onze-contrôles-sur-un-annuaire-fictif), depuis la page jusqu’à la relecture native.

### Décision sur les deux derniers écarts

| Question | Consulter et éditer des attributs techniques | Régler les options d’un compte |
| --- | --- | --- |
| Geste métier qui manquait | Relire une valeur avant de décider d’une correction | Savoir avant de cliquer pourquoi une option est fermée et ce que chaque choix entraîne |
| Ajouté en 3.5-24 | Lecture ciblée, cause du refus, réglage séparé pour la lecture et pour l’écriture | Actions comparées à l’état relu, cause de chaque lecture seule, effet de chaque case |
| Code | [Lecture native](../Rust/src/directory/field.rs), [panneau](../Rust/src/domenia/account_edit/reading.rs), [contrôle du schéma](../Rust/src/directory/account_edit/schema.rs) | [Disponibilité](../Rust/src/domenia/account_edit/availability.rs), [options et effets](../Rust/src/directory/account_edit/options.rs) |
| Tests à rejouer | [Panneau et réglages](../Tests/test-lecture-ad.js), [contrats natifs](../Rust/src/directory/banc/recette/attributs.rs) | [Règles de disponibilité](../Rust/src/domenia/account_edit/tests/options.rs), [contrats natifs](../Rust/src/directory/banc/recette/options.rs) |
| Manque fonctionnel | Aucun besoin relevé hors du catalogue. [Cinq propriétés candidates](COMPTES-AD.md#propriétés-retenues-candidates-et-refusées) attendent un usage identifié. | Aucun dans le sens du renforcement |
| Refus volontaire | Attribut inconnu, valeur binaire, système, calculée, liée ou à plusieurs valeurs hors listes téléphoniques | Carte à puce, délégations spéciales et toute bascule qui affaiblirait l’authentification |
| Preuve à obtenir | Schéma et délégations de lecture et d’écriture d’un vrai domaine | Conséquences des renforcements sur des comptes réels, délégation d’écriture |

Un service qui a besoin d’une partie refusée doit garder l’outil correspondant. Aucun des deux classements ne vaut autorisation de retirer l’outil actuel.

## Ce qui change en 3.5-23

| Parcours réexaminé | Comment le vérifier |
| --- | --- |
| Index et entretien | Dans [Espace local](COPIES-AD.md), rapprocher deux relevés d’unités, relire les écarts et régler l’intervalle en heures. Vérifier la préservation des copies protégées. |
| Appartenances et privilèges | Ouvrir un groupe et demander ses membres principaux. Comparer les indices par SID, nom et trace de protection avec la [fiche du groupe](APPARTENANCES-AD.md). |
| Unité, déplacement, retrait | Préparer une [création avec ponctuation](ANNUAIRE.md), un déplacement de groupe avec membres et le [retrait d’une feuille](COMPTES-AD.md). Vérifier que le changement d’identité annule la préparation. |
| Droits et contrôleurs | Filtrer les prérequis, copier le tableau, puis [contrôler les services](ANNUAIRE.md#diagnostic-des-contrôleurs) sur une sélection explicite. |
| Attributs et options | Vérifier les propriétés proposées et les indicateurs du compte. Ces deux lignes étaient alors partielles. |

La comparaison reprend les mêmes 47 lignes. La référence 2.1.10 entretient ses sauvegardes quand elle est ouverte et fusionne un relevé du parc sur action de l’opérateur. Son écran de droits décrit les prérequis hors connexion. La création d’une unité n’ajoute pas automatiquement de règles d’accès et le déplacement depuis la fiche exclut les branches. Ces distinctions ont guidé la vérification des parcours.

## Ce qui change en 3.5-22

| Parcours désormais couvert | Vérification possible sur une installation isolée |
| --- | --- |
| [Historique individuel](COPIES-AD.md) | Sur la fiche, repérer un changement de nom à GUID constant, puis distinguer une réutilisation de chemin par un autre objet. |
| [Diagnostic du poste](APPARTENANCES-AD.md) | Comparer les relevés matériels datés. Une contradiction entre le poste et son UUID interrompt la comparaison. |
| [Stratégies](APPARTENANCES-AD.md) | Rapprocher les liens lus dans l’annuaire et une liste de stratégies constatées fournie pour le même poste. La collecte de ce constat reste externe. |
| [Reprise après interruption](COMPTES-AD.md) | Fermer la fenêtre, refaire la recherche et rétablir les identités restant à traiter. Les instructions et les confirmations ne sont jamais réutilisées. |
| [Origine d’un ralentissement](ANNUAIRE.md) | Comparer les attentes natives, les temps de traitement et les volumes de lecture par famille de commandes. Les mesures ne représentent pas les octets transmis sur le réseau. |

En 3.5-22, onze parcours restaient partiels. La grille ci-dessous décrit l’état des 47 parcours en 3.5-28.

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
| Travailler hors connexion sur un index d’annuaire | Acquis | Trois copies de 2 000 objets maximum. Relevés par unité, rapprochement à la demande avec aperçu et confirmation, relecture des écarts par lots de huit. Les fiches nominatives restent locales. Limite de 64 unités et 4 Mio. | `synchro/data.js`, `synchro/run.js`, `synchro/park.js` |
| Conserver et entretenir une copie locale du parc | Acquis | Sauvegarde manuelle et périodique de 1 à 720 heures. Contrôle chaque minute au repos et rattrapage à la réouverture. Rotation avec préservation des protections. Aucun service en arrière-plan. | PAR-010 à 029, PAR-031 à 036, `parametres/donnees.js` |
| Écrire puis rejouer un filtre LDAP | Acquis | Assistant de huit conditions et filtre LDAP validé côté natif. **Comparer avant lecture** rapproche l’expression, le type, l’unité et la récursivité du résultat précédent, sans interroger le serveur. L’exécution reste volontaire. | `requetes/compose.js`, `requetes/ldap-editor.js` |
| Partager et versionner les requêtes d’annuaire | Acquis | Historique local de 40 versions, partage unitaire et bibliothèque JSON. Un fichier choisi peut être suivi à chaque ouverture de l’onglet pendant la session. Comparaison avant fusion et refus si le fichier ou l’espace local change. Les conflits à version égale conservent le filtre local. Pas de publication automatique. | `requetes/library.js`, `requetes/share.js`, `requetes/preview.js` |
| Explorer le schéma et exécuter des expressions arbitraires | Hors périmètre | Le catalogue de classes, l’analyse des index et les requêtes libres LDAP et WMI sont exclus du périmètre publié. | `schema/catalog.js`, `schema/workbench.js`, `requetes/wmi.js` |

Sources WAPTEXT – [recherche par identifiant](../Rust/src/directory/browse/identifiers.rs), [validation des filtres](../Rust/src/directory/browse/filter.rs), [assistant de recherche](../Rust/interface/ad-desk.js), [stockage local](../Rust/src/directory/desk.rs), [tests de lecture](../Rust/src/directory/browse/tests.rs) et [parcours de l’arbre](../Tests/test-arbre-ad.js).

## Lire et dépanner un compte

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Examiner les comptes à traiter | Acquis | Six alertes sur les résultats ou la copie, périmètres séparés et relecture volontaire de l’unité des alertes. Le contrôle écarte les lectures incomplètes, les identités ambiguës et les branches remplacées. Jusqu’à 2 000 comptes par relevé. Pas de surveillance permanente du domaine. | `comptes/gestion.js`, `comptes/scope.js` |
| Vérifier et corriger une fiche | Acquis | Correction unitaire ou brouillon multichamp. L’aperçu vérifie la même révision initiale. Chaque champ est confirmé puis relu séparément. Une série interrompue peut avoir appliqué les premiers champs. | FIC-007, FIC-009 à 011, `fiche/general.js` |
| Consulter et éditer des attributs techniques | Borné | Recherche, tri, copie locale, lecture ciblée et édition de propriétés autorisées. Trois listes téléphoniques modifiables par différence et [18 propriétés LDAP](COMPTES-AD.md) contrôlées dans le schéma à la lecture, à l’aperçu et avant envoi. Remplacement libre d’une valeur binaire ou d’un attribut inconnu refusé par décision. | FIC-001 et 002, `fiche/attributes.js`, Écritures |
| Déverrouiller un utilisateur ou réactiver un compte | Acquis | Déverrouillage d’un utilisateur et réactivation d’un utilisateur ou d’un ordinateur, selon l’état relu. | `fiche/account.js`, `comptes/detail.js` |
| Vérifier la dernière connexion sur le domaine | Acquis | Date la plus récente observée sur les contrôleurs identifiés par Windows, jusqu’à 16 sources, avec vérification d’identité et indication des lectures manquantes. La date peut rester inconnue. | FIC-041 et 042, `fiche/account.js` |
| Comprendre les verrouillages successifs | Acquis | Rapprochement de 20 verrouillages et de 100 échecs Kerberos au plus sur le même contrôleur et le même compte. Fenêtre de cinq minutes, période de 1 à 30 jours. Un rapprochement temporel ne suffit pas à établir la cause. | FIC-040 et 045, `comptes/lockouts.js` |
| Changer ou réinitialiser un mot de passe | Acquis | Saisie native, changement obligatoire facultatif à la réinitialisation et proposition de déverrouillage après vérification de la fiche. Le déverrouillage garde sa confirmation indépendante. | `fiche/account.js`, `comptes/detail.js` |
| Définir les règles de génération de mots de passe | Acquis | Générateur dans le dialogue Windows, de 16 à 64 caractères. Mémorisation facultative de la longueur et du choix des symboles. Indice local de composition, sans conservation de la valeur générée. | `comptes/rules.js` |
| Régler les options d’un compte | Borné | Neuf indicateurs expliqués, cinq renforcements combinables sur le même compte et retrait d’une exemption d’expiration, en plus de l’activation, de la désactivation et des échéances. Bascule libre des indicateurs de délégation, de carte à puce ou d’affaiblissement de l’authentification refusée par décision. | FIC-013 et 015 à 017, `fiche/account.js`, Écritures |
| Traiter plusieurs comptes | Acquis | Séries guidées de réactivation, déverrouillage, désactivation, échéance et changement obligatoire. Relecture par cible, confirmation individuelle, arrêt, bilan et reprise des comptes non envoyés. | `comptes/batch.js` |

Sources WAPTEXT – [profils de connexion](../Rust/src/directory/accounts.rs), [édition des comptes](../Rust/src/directory/account_edit.rs), [verrouillages et dernières connexions](../Rust/src/directory/lockouts.rs), [mots de passe](../Rust/src/directory/password.rs) et [générateur Windows](../Rust/src/directory/password/generator.rs).

## Gérer les appartenances et les objets

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Lire les appartenances dans les deux sens | Acquis | Liens directs, imbriqués et membres du groupe principal recherchés depuis le groupe sur le périmètre AD géré. Vérification du SID, de l’identité et de la révision. Jusqu’à 20 000 entrées, 4 Mio et 30 secondes. Une coupure laisse un résultat partiel. Une liste masquée au compte actif est annoncée. | `fiche/groups.js`, `fiche/members.js` |
| Expliquer le lien entre un compte et un groupe précis | Acquis | Explication depuis l’une ou l’autre fiche. Distinction du groupe principal, du lien direct et du chemin indirect. Vérification transitive indépendante du chemin observé hors groupe principal. Un refus laisse le résultat indéterminé. | FIC-021 et 027, AUD-013, `fiche/groups.js` |
| Repérer les groupes à privilèges et le groupe principal | Acquis | Indice par SID reconnu, nom usuel et trace de protection. Contrôle du groupe principal et comparaison des relations. Un indice ne démontre aucun droit effectif sur une ressource. | FIC-005 et 026, TRV-195, `relations/compare.js` |
| Comparer deux comptes | Acquis | Comparaison des groupes, des chemins observés et du groupe principal. Les deux parcours indiquent leurs étapes communes et les données manquantes. Un chemin court par groupe et par compte, jusqu’à six niveaux. Les chemins alternatifs et les droits effectifs ne sont pas calculés. | `relations/compare.js`, `relations/graph.js` |
| Ajouter ou retirer des membres | Acquis | Préparation de 25 liens au plus, contrôle des deux identités et de la délégation, confirmation par lien et suivi exportable. Une réponse incertaine arrête la série. | `fiche/groups.js`, `fiche/members.js`, Écritures |
| Créer une unité d’organisation | Acquis | Parent géré, contrôle d’unicité, ponctuation échappée, adresse et description facultatives. Lecture des protections avant et après. Les permissions ne sont pas modifiées. | FIC-020, `fiche/members.js`, Écritures |
| Déplacer un objet | Acquis | Poste, utilisateur et groupes ordinaires de distribution ou de sécurité sans parent, y compris avec membres directs. Liste complète de 500 membres au plus vérifiée par chemin. Pas de branche, groupe protégé, groupe principal détecté ou destination hors des unités gérées. | FIC-018, Écritures |
| Supprimer un objet autre qu’un groupe | Acquis | Sur diagnostic, une unité vide ou un compte utilisateur ou ordinateur désactivé sans groupe direct. Deux contrôles du dossier et deux saisies, relecture native, refus des dépendances détectées ou des groupes illisibles, reçu et vérification. Pas de suppression en cascade. | FIC-008, Écritures |

Vérifications disponibles dans [les appartenances](../Rust/src/directory/membership.rs), [les contrôles de protection](../Rust/src/directory/ldap/membership.rs), [les chemins imbriqués](../Rust/src/directory/browse/nested.rs), [la suppression de groupe](../Rust/src/directory/ldap/group_lifecycle.rs) et [l’annulation d’une création d’unité](../Rust/src/directory/ou_undo.rs).

## Contrôler les droits et la santé de l’annuaire

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Déterminer le compte et l’accès requis | Acquis | Table de 54 opérations, familles, effets, transports, profils et droits nécessaires. Recherche, tri, état des fonctionnalités et copie CSV. Les indices de délégation de la fiche restent distincts des prérequis. | CPT-010, CPT-019 et 020, `comptes/droits.js` |
| Lire les délégations sur un objet | Acquis | Lecture volontaire sur une fiche relue. Propriétaire par SID, héritage, autorisations et refus agrégés, droits de lecture et d’écriture des propriétés. Aucun calcul des droits effectifs d’une personne. | AUD-014, 015 et 021, `fiche/rights.js` |
| Expliquer les stratégies applicables | Acquis | Stratégie de mot de passe, liens directs, héritage sur six unités et blocage. Comparaison locale avec un constat daté de 100 noms ou GUID maximum fourni par le technicien. Les liens ne prouvent pas à eux seuls l’application des stratégies. | AUD-011, 016 et 017, `audit/object.js` |
| Vérifier la santé des contrôleurs | Acquis | RootDSE sur 16 contrôleurs au plus. Sur confirmation, état de six services et partenaires de réplication entrants de la partition du domaine pour un à dix contrôleurs. Les échecs de lecture sont distingués des services arrêtés. Comparaison avec un relevé fourni toujours disponible. | AUD-004 à 007, `audit/controllers.js` |
| Examiner l’historique individuel et les anomalies d’identité | Acquis | Historique individuel sur demande, par GUID. Écarts entre copies, affectations et collectes, réutilisation de compte, de chemin ou de DNS. Limité aux lectures conservées. Une absence ne démontre pas une suppression. | `fiche/history.js`, `audit/identities.js` |

Sources WAPTEXT – [guide des droits](ANNUAIRE.md), [champs visibles sur la fiche](../Rust/src/directory/browse/result.rs), [lecture de la stratégie](../Rust/src/directory/ldap/policy.rs), [état des contrôleurs](../Rust/src/directory/lockouts/health.rs) et [contrôle des permissions](../Tests/test-permissions.js).

## Du compte au poste et au suivi

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Retrouver les machines d’un utilisateur | Acquis | Liens entre comptes et observations WAPT, distinction du dernier compte connu, contrôle des ambiguïtés et retour à la sélection dans Postes. Une observation ne garantit pas une session active. | `fiche/relations.js`, `relations/subject.js` |
| Déclarer une affectation entre une personne et un poste | Acquis | Déclaration, retrait réversible et arbitrage par poste. Fusion entre consoles par fichier privé de GUID après résolution des deux fiches locales. Jusqu’à 100 postes par saisie et 500 par profil. Les suppressions ne se propagent pas. | REL-001 à 016 et 032 à 043, `relations/panels.js` |
| Rechercher des machines quand les observations manquent | Acquis | Recherche de candidats par compte, observation, affectation passée et unité. Un indice permet d’étendre la recherche dans les copies. Les candidats sont à confirmer. | REL-019 à 031, `relations/subject.js` |
| Diagnostiquer un poste | Acquis | Inventaire WAPT, WMI et DMI et bilan Windows volontaire. Jusqu’à dix mesures matérielles disponibles, comparaison à GUID et UUID concordants, suspension sur conflit d’identité. | `poste/inventory.js`, `poste/diagnostic.js`, `poste/readings.js` |
| Piloter une campagne de relevés par unité | Acquis | Six campagnes nommées au plus dans la limite de 4 Mio du profil. Périmètres figés, reprise des éléments manquants et relecture des mesures périmées, suppression confirmée. Une campagne sélectionnée à la fois, sans lectures distantes parallèles. | TRV-109 et 249, OPE-027 à 029, `rechercher/survey-progress.js`, `operations/runs.js` |
| Constituer un dossier d’assistance | Acquis | Procédures guidées versionnées, jusqu’à dix suivis avec étapes, notes, comparaison datée sur une même identité et compte rendu réutilisable. Les constats incomplets sont signalés. Les commandes AD restent indépendantes du modèle de procédure. | `assistance/workshop.js`, `assistance/recipes.js`, `assistance/documents.js` |
| Superviser les résultats | Acquis | [Supervision](SUPERVISION.md) charge les mesures avec le parc. Recalcul des sondes en mémoire et actualisation des widgets expirés sur place, avec contrôle facultatif toutes les cinq minutes dans la vue ouverte. | `accueil/personal-probes.js`, `accueil/refresh.js`, `requetes/board-widgets.js`, `board-transfer.js` |
| Régler la fraîcheur des collectes | Acquis | Trois profils modifiables, durées par type d’objet de 5 minutes à 7 jours, tailles et plages UTC par famille. Les widgets et sondes existants conservent leur validité propre. Les lectures restent séquentielles. | PAR-038 à 041, `parametres/collecte.js` |
| Reprendre une intervention interrompue | Acquis | Progression facultative protégée dans le profil Windows. Chaque cible est retirée avant envoi. Nouvelle recherche, contrôle des identités et nouvelle décision après fermeture. Aucun rejeu automatique ou retour arrière général. | OPE-009 et 010, OPE-022 à 026, `operations/receipts.js` |
| Expliquer un ralentissement | Acquis | Mesures locales des campagnes et historique des 256 dernières commandes AD. Volumes JSON des lectures projetées, temps des appels natifs, médiane, P95, maximum et échecs. Export agrégé sans identité. | OPE-030 à 036, `operations/stats.js` |
| Distribuer les réglages | Acquis | Transfert JSON des versions actives des filtres, vues nommées et cadences, avec aperçu et gestion des conflits. Les données de travail restent locales. Le fichier maître portable demeure indépendant. | `parametres/configuration-distribuable.js`, `parametres/preferences.js` |
| Joindre une machine au domaine | Hors périmètre | Le renommage et le rangement d’un poste déjà géré ne réalisent aucune jonction. | Choix de périmètre du projet |

Sources WAPTEXT pour ces parcours – [relations entre comptes et postes](../Tests/test-relations.js), [diagnostic Windows](../Rust/src/ops/diagnostic.rs), [supervision](SUPERVISION.md), [reprise](../Rust/src/directory/recovery.rs), [journal](../Rust/src/directory/journal.rs) et [configuration portable](CONFIGURATION.md).

## Priorités de remplacement

1. Contrôler les délégations, l’héritage des stratégies et les lectures partielles sur une unité de recette isolée.
2. Étendre les opérations en série en conservant une validation indépendante de chaque cible et la distinction entre refus et résultat incertain.
3. Faire valider les deux parcours bornés par les personnes chargées du schéma et de la sécurité. Les noms d’attribut ne sont jamais une autorisation à eux seuls.

## Vérifications avant remplacement

1. Sur une unité de recette isolée, comparer les résultats d’un compte en lecture seule et d’un compte délégué. Vérifier les dates inconnues, les échéances du compte et du mot de passe ainsi que les attributs masqués.
2. Créer un groupe d’essai vide, relire sa portée et son identité, ajouter un membre de test puis vérifier le refus de suppression. Après retrait, vérifier l’annulation de la confirmation et la relecture du groupe avant toute suppression autorisée.
3. Contrôler une modification concurrente et une réponse incertaine. Reprendre par le reçu sans rejouer l’écriture. Vérifier qu’aucune fiche personnelle ne figure dans une copie portable.
4. Tester avec deux contrôleurs distincts puis une seule source disponible. Vérifier la période choisie, les lectures indisponibles, les valeurs inconnues et l’absence de conclusion sur les contrôleurs non interrogés.
5. Contrôler une série interrompue, la reprise d’une collecte et la restauration d’une copie locale. Vérifier qu’aucune lecture en cache ne remplace la relecture préalable à une écriture.
6. Dans une unité de test jetable, vérifier que l’annulation est refusée après modification, ajout d’un enfant, changement de compte ou expiration du délai. Ouvrir les trois formats du bilan et vérifier que les totaux suivent le filtre sans afficher les identités.
7. Rejouer les parcours reliant utilisateur, groupe et poste avec des homonymes, un relevé incomplet et une observation ancienne. Conserver les limites rencontrées dans la [recette Windows](RECETTE-WINDOWS.md).

8. Dans le domaine de test, vérifier le refus de retrait d’un compte actif, d’une unité avec un enfant masqué, et d’un objet dont la révision change après aperçu. Utiliser uniquement des objets jetables pour le contrôle positif.
9. Sur un contrôleur de test autorisé, distinguer un service arrêté d’une lecture interdite. Vérifier qu’aucune lecture de service n’a lieu sans sélection et confirmation et qu’un ancien choix est refusé après actualisation.

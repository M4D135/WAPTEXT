# Couverture de l’annuaire dans WAPTEXT 3.5-20

Pour une intervention courante, partez de **Explorateur AD**, ouvrez une fiche et vérifiez ses groupes avant de rejoindre **Postes**. Pour conserver une copie hors connexion ou comparer deux constats, utilisez **Espace local**. Les principaux écarts concernent l’édition des attributs, les opérations en série, les stratégies appliquées et la synchronisation entre consoles.

Le [guide de l’annuaire](ANNUAIRE.md) décrit les commandes. Cette comparaison complète la [matrice générale](PARITE.md) pour WAPTEXT 3.5-20. Elle s’appuie sur l’interface de référence **2.1.10**, son catalogue fonctionnel et sa documentation des écritures.

Sur les 167 modules de pages de la référence, 152 ont la même empreinte que dans la version 2.0.8 examinée auparavant. Les 15 modules modifiés ont été revus. La colonne **Référence** indique les modules concernés ou les identifiants du catalogue. La mention **Écritures** signale une opération décrite dans la documentation technique. Sa présence dans cette documentation ne garantit pas qu’une commande soit accessible dans chaque interface. Les règles signalées comme non raccordées ne sont pas comptées comme des parcours opérationnels.

Sur les **47 parcours** examinés, **7 sont acquis, 38 partiels, 0 manquant et 2 hors périmètre**. Chaque ligne regroupe plusieurs fonctions. Une seule opération disponible peut suffire à qualifier une ligne de partielle. Par exemple, la suppression hors groupes se limite à l’annulation très encadrée de la création d’une unité. La réinitialisation du mot de passe est aussi classée partielle, car le déverrouillage reste distinct.

**Acquis** désigne un parcours couvert dans les limites du besoin nommé. **Partiel** indique un écart fonctionnel explicite. **Manquant** signifie qu’aucun équivalent n’a été identifié. **Hors périmètre** signale une exclusion explicite. Ce bilan de code ne constitue ni une recette sur un domaine réel ni un pourcentage d’avancement.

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
| Définir une unité de travail par défaut | Partiel | Le profil borne les lectures. Enregistrez une sous-unité préférée puis utilisez **Reprendre mon unité** pour relire son identité. Il manque la propagation automatique aux écrans avec exceptions locales. | PAR-047 à 048, RCH-005, `accueil/ou-picker.js` |
| Retrouver directement un objet | Acquis | Nom, compte, préfixe et DNS. En mode exact, saisissez un GUID avec `guid:`, un SID avec `sid:` ou un DN complet avec ou sans `dn:`. L’objet doit relever du type et de la branche choisis. Le contrôle des descendants suit l’option des sous-unités. | `fiche/empty.js`, `rechercher/bar.js` |
| Reprendre une recherche | Acquis | Critères mémorisés, relecture de l’unité puis retour à la page repérée par GUID. Les filtres locaux s’appliquent aux lignes reçues. | `rechercher/history.js`, `rechercher/library.js` |
| Choisir les résultats à conserver | Partiel | Jusqu’à 100 identités sélectionnées par GUID, conservées si elles réapparaissent à la relecture. Export de la sélection ou de la liste visible et rapprochement avec Postes. Les sondes collectives et le résumé de sélection pour ticket restent limités. | RCH-060, 097 et 126, TRV-149, `rechercher/results.js`, `rechercher/query-selection.js` |
| Préparer des vues de recherche réutilisables | Acquis | Jusqu’à 20 vues de colonnes nommées par type, rappel local, contrôle de concurrence et restauration de la dernière suppression pour chaque type. | RCH-053, 054, 134 et 136, `rechercher/library.js` |
| Examiner les écarts entre deux lectures | Partiel | Empreintes des recherches complètes jusqu’à 800 lignes. L’audit des copies compare les identités communes aux deux dernières. Les absences et déplacements restent à confirmer par relecture. | `rechercher/reconcile.js`, `synchro/snapshots.js` |
| Travailler hors connexion sur un index d’annuaire | Partiel | Trois copies locales de 2 000 objets maximum. Recensement manuel avec reprise de 64 unités au plus. [Comparaison des lots hors ligne](MIGRATION-HORS-LIGNE.md) isolée des identités actives. Pas d’index partagé ni de synchronisation incrémentielle du domaine. | `synchro/data.js`, `synchro/run.js`, `synchro/park.js` |
| Conserver et entretenir une copie locale du parc | Partiel | Sauvegarde manuelle et automatique facultative à la première écriture admissible de la journée UTC. Jusqu’à 30 sauvegardes par compte et périmètre avec protection avant restauration. Aucune sauvegarde planifiée lorsque la console est fermée. | PAR-010 à 029, PAR-031 à 036, `parametres/donnees.js` |
| Écrire puis rejouer un filtre LDAP | Partiel | Cinq exemples, onze attributs acceptés, validation native et assistant visuel de huit conditions combinées par « toutes » ou « au moins une ». Les aperçus comparatifs avant exécution restent limités. | `requetes/compose.js`, `requetes/ldap-editor.js` |
| Partager et versionner les requêtes d’annuaire | Partiel | Modèles par titre, comparaison et restauration. Partage manuel du titre, de la version et du filtre dans un document strict. Les conflits donnent lieu à un aperçu puis une nouvelle version. Pas de bibliothèque réseau synchronisée. | `requetes/library.js`, `requetes/share.js`, `requetes/preview.js` |
| Explorer le schéma et exécuter des expressions arbitraires | Hors périmètre | Le catalogue de classes, l’analyse des index et les requêtes libres LDAP et WMI sont exclus du périmètre publié. | `schema/catalog.js`, `schema/workbench.js`, `requetes/wmi.js` |

Sources WAPTEXT – [recherche par identifiant](../Rust/src/directory/browse/identifiers.rs), [validation des filtres](../Rust/src/directory/browse/filter.rs), [assistant de recherche](../Rust/interface/ad-desk.js), [stockage local](../Rust/src/directory/desk.rs), [tests de lecture](../Rust/src/directory/browse/tests.rs) et [parcours de l’arbre](../Tests/test-arbre-ad.js).

## Lire et dépanner un compte

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Examiner les comptes à traiter | Partiel | Indicateurs sur les résultats reçus et filtres d’état, activité, échéances et changement obligatoire. La synthèse reste liée au relevé courant. Pas de suivi consolidé des urgences sur le domaine. | `comptes/gestion.js`, `comptes/scope.js` |
| Vérifier et corriger une fiche | Partiel | Édition d’un champ à la fois, dont le responsable d’un utilisateur, le gestionnaire d’un groupe ou d’un poste et l’emplacement d’un poste. Aperçu puis contrôle de la révision. Pas de fusion de plusieurs champs d’un brouillon. | FIC-007, FIC-009 à 011, `fiche/general.js` |
| Consulter et éditer des attributs techniques | Partiel | **Attribut sélectionné** montre le nom LDAP, le format, la longueur maximale et la valeur lisible du champ choisi. La correction est limitée à un seul champ texte ou lien proposé. Aucun éditeur brut de valeurs binaires ou multivaluées. | FIC-001 et 002, `fiche/attributes.js`, Écritures |
| Déverrouiller un utilisateur ou réactiver un compte | Acquis | Déverrouillage d’un utilisateur et réactivation d’un utilisateur ou d’un ordinateur, selon l’état relu. | `fiche/account.js`, `comptes/detail.js` |
| Vérifier la dernière connexion sur le domaine | Partiel | En complément de la date répliquée, lecture à la demande du contrôleur de session et de l’émulateur PDC si distinct. Seule la date la plus récente observée est présentée. Les autres contrôleurs ne sont pas consultés. | FIC-041 et 042, `fiche/account.js` |
| Comprendre les verrouillages successifs | Partiel | Jusqu’à 20 événements 4740 sur 24 heures, 3, 7 ou 30 jours. Priorité au PDC, contrôleur de session indiqué en repli si le PDC est inconnu. Pas de rapprochement avec les refus d’authentification précédents. | FIC-040 et 045, `comptes/lockouts.js` |
| Changer ou réinitialiser un mot de passe | Partiel | Changement ou réinitialisation déléguée avec saisie native et option de changement à la prochaine connexion. Le déverrouillage exige une intervention distincte. La référence propose aussi de l’enchaîner. | `fiche/account.js`, `comptes/detail.js` |
| Définir les règles de génération de mots de passe | Partiel | Générateur dans la boîte Windows de réinitialisation, de 16 à 64 caractères avec option de symboles. Pas de profil réutilisable de règles ni de notation locale de la complexité. | `comptes/rules.js` |
| Régler les options d’un compte | Partiel | Désactivation, échéance du compte et changement obligatoire proposés séparément selon la cible et son état. Les réglages avancés de sécurité du compte restent exclus de l’éditeur. | FIC-013 et 015 à 017, `fiche/account.js`, Écritures |
| Traiter plusieurs comptes | Partiel | Séries de réactivation et de déverrouillage avec contrôle de chaque cible, confirmation individuelle, arrêt et bilan. Pas de traitement collectif pour les échéances, la désactivation ou le changement obligatoire. | `comptes/batch.js` |

Sources WAPTEXT – [profils de connexion](../Rust/src/directory/accounts.rs), [édition des comptes](../Rust/src/directory/account_edit.rs), [verrouillages et dernières connexions](../Rust/src/directory/lockouts.rs), [mots de passe](../Rust/src/directory/password.rs) et [générateur Windows](../Rust/src/directory/password/generator.rs).

## Gérer les appartenances et les objets

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Lire les appartenances dans les deux sens | Partiel | Relations directes et indirectes avec un chemin par objet, six niveaux au maximum et cycles signalés. La lecture ascendante peut inclure le groupe principal. La liste descendante ne reconstitue pas les membres par groupe principal. | `fiche/groups.js`, `fiche/members.js` |
| Expliquer le lien entre un compte et un groupe précis | Partiel | Sur une fiche relue, **Expliquer le lien** vérifie le groupe demandé et distingue lien direct, principal, indirect ou résultat indéterminé. Un parcours sans lien observé reste limité à la branche. Pas de confirmation transitive indépendante par le contrôleur. | FIC-021 et 027, AUD-013, `fiche/groups.js` |
| Repérer les groupes à privilèges et le groupe principal | Partiel | Le groupe principal est vérifié par SID et relu dans la branche gérée. Certains groupes d’administration connus sont signalés par SID. Ni le nom seul ni l’absence de marqueur ne permettent de conclure sur les droits. | FIC-005 et 026, TRV-195, `relations/compare.js` |
| Comparer deux comptes | Partiel | Comparatif direct des fiches datées puis relecture volontaire de deux utilisateurs ou de deux ordinateurs. Le rapprochement par GUID montre groupes principaux, liens directs et chemins indirects. Il manque le graphe complet et le calcul des droits effectifs. | `relations/compare.js`, `relations/graph.js` |
| Ajouter ou retirer des membres | Partiel | Une relation directe à la fois entre groupe autorisé et utilisateur ou ordinateur. La préparation de plusieurs changements avec aperçu et vérification par lien reste à couvrir. | `fiche/groups.js`, `fiche/members.js`, Écritures |
| Créer une unité d’organisation | Partiel | Création d’une sous-unité vide avec nom et description facultative, contrôle du parent et confirmation. La console n’ajoute aucune protection contre la suppression accidentelle. | FIC-020, `fiche/members.js`, Écritures |
| Déplacer un objet | Partiel | Rangement des postes et déplacement d’un utilisateur vers une sous-unité chargée et contrôlée. Pas de changement de nom pendant le déplacement d’un utilisateur ni de destination libre vers tout conteneur du domaine. | FIC-018, Écritures |
| Supprimer un objet autre qu’un groupe | Partiel | Annulation limitée à une unité nouvellement créée. L’opérateur doit présenter un reçu du même compte datant de moins de deux heures. L’unité doit être vide, inchangée, sans protection ni lien de stratégie. Aucune suppression générale d’utilisateur, de poste ou d’OU existante. | FIC-008, Écritures |

Vérifications disponibles dans [les appartenances](../Rust/src/directory/membership.rs), [les contrôles de protection](../Rust/src/directory/ldap/membership.rs), [les chemins imbriqués](../Rust/src/directory/browse/nested.rs), [la suppression de groupe](../Rust/src/directory/ldap/group_lifecycle.rs) et [l’annulation d’une création d’unité](../Rust/src/directory/ou_undo.rs).

## Contrôler les droits et la santé de l’annuaire

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Déterminer le compte et l’accès requis | Partiel | Panneau repliable des prérequis par opération, avec profil, droit et transport. Les comptes affichés et les indices de délégation ne remplacent ni un test de chaque accès ni une vérification des ports. | CPT-010, CPT-019 et 020, `comptes/droits.js` |
| Lire les délégations sur un objet | Partiel | La fiche indique les propriétés que l’annuaire signale modifiables parmi les champs proposés. Liste absente ou incomplète signalée. Aucun détail du propriétaire, des entrées d’autorisation ou de leur héritage. | AUD-014, 015 et 021, `fiche/rights.js` |
| Expliquer les stratégies applicables | Partiel | Lecture de la stratégie de mot de passe de l’utilisateur et des six premiers liens directs de son unité au maximum. Les valeurs du domaine peuvent n’être qu’une référence. Pas de calcul de l’héritage complet ni du résultat de stratégie appliqué au poste. | AUD-011, 016 et 017, `audit/object.js` |
| Vérifier la santé des contrôleurs | Partiel | Sur demande, état de synchronisation, catalogue global prêt ou non, heure déclarée et durée de lecture de RootDSE. Contrôleur de session et PDC si distinct. Les valeurs illisibles restent inconnues. Aucun contrôle des services ou des partenaires de réplication. | AUD-004 à 007, `audit/controllers.js` |
| Examiner l’historique individuel et les anomalies d’identité | Partiel | Historique de la session sur une identité et recherche de doublons dans les copies locales. Il manque une chronologie intersessions exhaustive et un audit sur l’ensemble du domaine. | `fiche/history.js`, `audit/identities.js` |

Sources WAPTEXT – [guide des droits](ANNUAIRE.md), [champs visibles sur la fiche](../Rust/src/directory/browse/result.rs), [lecture de la stratégie](../Rust/src/directory/ldap/policy.rs), [état des contrôleurs](../Rust/src/directory/lockouts/health.rs) et [contrôle des permissions](../Tests/test-permissions.js).

## Du compte au poste et au suivi

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Retrouver les machines d’un utilisateur | Acquis | Liens entre comptes et observations WAPT, distinction du dernier compte connu, contrôle des ambiguïtés et retour à la sélection dans Postes. Une observation ne garantit pas une session active. | `fiche/relations.js`, `relations/subject.js` |
| Déclarer une affectation entre une personne et un poste | Partiel | Affectations locales fondées sur les copies hors connexion, comparaison aux observations, aperçu et annulation de l’import. Limites de 100 postes par import et 500 affectations par profil. Pas de résolution de conflits entre consoles. | REL-001 à 016 et 032 à 043, `relations/panels.js` |
| Rechercher des machines quand les observations manquent | Partiel | Inventaire, relevé WMI ciblé et comparaison aux affectations locales. La collecte relit des objets déjà identifiés. Il manque la recherche de candidats à partir d’indices complémentaires lorsqu’aucune machine n’est connue. | REL-019 à 031, `relations/subject.js` |
| Diagnostiquer un poste | Partiel | Inventaire WAPT, WMI et DMI reconnus, bilan Windows volontaire, services, partages, journaux et LAPS selon les droits. Les sondes configurables gardent 30 mesures agrégées. Pas de chronologie matérielle complète par machine. | `poste/inventory.js`, `poste/diagnostic.js`, `poste/readings.js` |
| Piloter une campagne de relevés par unité | Partiel | Périmètre figé depuis une recherche, relecture des identités par lots, rapprochement WAPT et reprise des résultats manquants. Une campagne à la fois. Pas de suivi individuel de sondes réseau ou matérielles. | TRV-109 et 249, OPE-027 à 029, `rechercher/survey-progress.js`, `operations/runs.js` |
| Constituer un dossier d’assistance | Acquis | Procédures guidées versionnées, jusqu’à dix suivis avec étapes, notes, comparaison datée sur une même identité et compte rendu réutilisable. Les constats incomplets sont signalés. Les commandes AD restent indépendantes du modèle de procédure. | `assistance/workshop.js`, `assistance/recipes.js`, `assistance/documents.js` |
| Superviser les résultats | Partiel | Jusqu’à 20 widgets AD et 20 sondes réutilisables dans [Supervision](SUPERVISION.md), avec validité, seuils et présentations. Les mesures se rechargent avec le parc. Les actualisations LDAP sont lancées depuis l’espace local, sans interrogation périodique du domaine. | `accueil/personal-probes.js`, `accueil/refresh.js`, `requetes/board-widgets.js`, `board-transfer.js` |
| Régler la fraîcheur des collectes | Partiel | Ancienneté des copies, plage de collecte en UTC, lots de 1 à 20 lectures, réglage par défaut et par indicateur de 5 minutes à 7 jours pour les sondes et widgets. Pas de collecte parallèle. | PAR-038 à 041, `parametres/collecte.js` |
| Reprendre une intervention interrompue | Partiel | Reçus locaux, relecture d’identité et visa manuel daté. Un visa consigne le constat de l’opérateur sans rejouer l’écriture. Après renommage confirmé, seul le déplacement restant peut être reproposé. Pas de compensation générale. | OPE-009 et 010, OPE-022 à 026, `operations/receipts.js` |
| Expliquer un ralentissement | Partiel | Mesures des lectures AD en campagne, avec médiane, 95ᵉ percentile et durée maximale. Pas de ventilation par famille pour toutes les opérations ni d’attribution des blocages de l’interface. | OPE-030 à 036, `operations/stats.js` |
| Distribuer les réglages | Partiel | Fichier maître portable, paramètres compatibles et modules activables. Copies de travail, affectations, modèles locaux et reçus privés restent séparés de la configuration distribuable. | `parametres/configuration-distribuable.js`, `parametres/preferences.js` |
| Joindre une machine au domaine | Hors périmètre | Le renommage et le rangement d’un poste déjà géré ne réalisent aucune jonction. | Choix de périmètre du projet |

Sources WAPTEXT pour ces parcours – [relations entre comptes et postes](../Tests/test-relations.js), [diagnostic Windows](../Rust/src/ops/diagnostic.rs), [supervision](SUPERVISION.md), [reprise](../Rust/src/directory/recovery.rs), [journal](../Rust/src/directory/journal.rs) et [configuration portable](CONFIGURATION.md).

## Priorités de remplacement

1. Contrôler les délégations, l’héritage des stratégies et les lectures partielles sur une unité de recette isolée.
2. Étendre les opérations en série en conservant une validation indépendante de chaque cible et la distinction entre refus et résultat incertain.
3. Étudier la synchronisation entre consoles, les conflits d’affectation et la conservation des données privées avant tout partage d’index.

## Vérifications avant remplacement

1. Sur une unité de recette isolée, comparer les résultats d’un compte en lecture seule et d’un compte délégué. Vérifier les dates inconnues, les échéances du compte et du mot de passe ainsi que les attributs masqués.
2. Créer un groupe d’essai vide, relire sa portée et son identité, ajouter un membre de test puis vérifier le refus de suppression. Après retrait, vérifier l’annulation de la confirmation et la relecture du groupe avant toute suppression autorisée.
3. Contrôler une modification concurrente et une réponse incertaine. Reprendre par le reçu sans rejouer l’écriture. Vérifier qu’aucune fiche personnelle ne figure dans une copie portable.
4. Tester avec deux contrôleurs distincts puis une seule source disponible. Vérifier la période choisie, les lectures indisponibles, les valeurs inconnues et l’absence de conclusion sur les contrôleurs non interrogés.
5. Contrôler une série interrompue, la reprise d’une collecte et la restauration d’une copie locale. Vérifier qu’aucune lecture en cache ne remplace la relecture préalable à une écriture.
6. Dans une unité de test jetable, vérifier que l’annulation est refusée après modification, ajout d’un enfant, changement de compte ou expiration du délai. Ouvrir les trois formats du bilan et vérifier que les totaux suivent le filtre sans afficher les identités.
7. Rejouer les parcours reliant utilisateur, groupe et poste avec des homonymes, un relevé incomplet et une observation ancienne. Conserver les limites rencontrées dans la [recette Windows](RECETTE-WINDOWS.md).

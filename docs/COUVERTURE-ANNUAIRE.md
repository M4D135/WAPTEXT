# Couverture de l’annuaire dans WAPTEXT 3.5-15

Pour une intervention courante, commencez dans **Explorateur AD**. Retrouvez le compte, ouvrez sa fiche, vérifiez ses groupes et rejoignez **Postes** si vous devez examiner une machine. L’index hors connexion, la modification en série des comptes et la comparaison des accès indirects restent les principaux écarts pour un remplacement complet.

Le [guide de l’annuaire](ANNUAIRE.md) décrit les commandes. Cette comparaison complète la [matrice générale](PARITE.md) pour WAPTEXT 3.5-14 et les ajouts de la 3.5-15. Elle s’appuie sur l’interface de référence **2.1.10**, son catalogue fonctionnel et sa documentation des écritures.

Sur les 167 modules de pages de la référence, 152 ont la même empreinte que dans la version 2.0.8 examinée auparavant. Les 15 modules modifiés ont été revus. La colonne **Référence** indique les modules concernés ou les identifiants du catalogue. La mention **Écritures** signale une opération décrite dans la documentation technique. Sa présence dans cette documentation ne garantit pas qu’une commande soit accessible dans chaque interface. Les règles signalées comme non raccordées ne sont pas comptées comme des parcours opérationnels.

Le bilan détaillé porte sur **47 parcours** regroupant plusieurs fonctions. Cinq sont couverts, 25 le sont en partie, 15 restent à intégrer et deux sont hors du périmètre actuel. Ce regroupement ne mesure pas un pourcentage d’avancement.

**Acquis** désigne un parcours présent dans le code. **Partiel** précise sa limite. **Manquant** indique qu’aucun équivalent n’a été identifié. **Hors périmètre** signale une exclusion explicite. Ces états ne constituent pas une recette sur un domaine réel.

## Ce qui change en 3.5-15

| Besoin | En 3.5-14 | En 3.5-15 |
| --- | --- | --- |
| Prévenir un utilisateur avant l’échéance de son mot de passe | Échéance consultable en détail. Le filtre à 14 jours concernait le compte. | Filtre distinct à 14 jours sur le mot de passe. Une échéance inconnue reste distincte d’une absence d’expiration. |
| Repérer les utilisateurs inactifs | Ancienneté filtrable sur les ordinateurs. | Ancienneté de la dernière connexion répliquée également disponible sur les utilisateurs. Une date manquante ne classe pas la personne parmi les inactifs. |
| Identifier un interlocuteur ou un groupe | Fiche centrée sur l’état et les appartenances. | Lecture ciblée des coordonnées professionnelles, du responsable, de la description et du type de groupe selon l’objet et les droits. |
| Retrouver les observations d’une même identité | Historique organisé par recherche. | La fiche rassemble les lectures de la session sur le même type d’objet et le même GUID, avec les évolutions observées. |
| Créer un groupe métier | Aucun parcours de création. | Depuis une unité d’organisation gérée, préparation d’un groupe vide de sécurité ou de distribution, contrôle de l’unité et confirmation. |
| Supprimer un groupe métier | Aucun parcours de suppression. | Depuis la fiche relue, contrôle du groupe et de ses liens, avertissement et confirmation. La console bloque les groupes protégés et ceux dont elle détecte les liens. |

Les deux dernières lignes concernent le parcours dédié aux groupes métier dans WAPTEXT. La référence décrit une suppression générique d’objet et la création d’unités d’organisation. Ces opérations couvrent des besoins différents. Un groupe vide peut toujours porter des autorisations sur des ressources. **Recréer son nom ne restaure pas son identité de sécurité.**

Sources WAPTEXT pour ces ajouts – [lecture LDAP](../Rust/src/directory/ldap.rs), [états et champs de la fiche](../Rust/src/directory/browse/result.rs), [préparation des groupes](../Rust/src/directory/group_lifecycle.rs) et [contrôles lors de l’écriture](../Rust/src/directory/ldap/group_lifecycle.rs).

## Rechercher, relire et comparer

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Choisir une unité et parcourir ses enfants | Acquis | Arbre des unités et conteneurs, chemin complet, clavier, épingles de session, lecture par niveau et recherche dans les descendants. | `rechercher/tree-memory.js`, `rechercher/results.js` |
| Définir une unité de travail par défaut | Partiel | La branche de lecture du profil délimite les recherches. Il manque un choix de travail commun à l’intérieur de cette branche, hérité par les écrans sauf choix local explicite. | PAR-047 à 048, RCH-005, `accueil/ou-picker.js` |
| Retrouver directement un objet | Partiel | Recherche par nom, compte, préfixe et DNS. La relecture par GUID d’une fiche conservée ne couvre pas la saisie libre de tous les identifiants, notamment le SID. | `fiche/empty.js`, `rechercher/bar.js` |
| Reprendre une recherche | Acquis | Critères mémorisés, relecture de l’unité puis retour à la page repérée par GUID. Les filtres locaux s’appliquent aux lignes reçues. | `rechercher/history.js`, `rechercher/library.js` |
| Choisir les résultats à conserver | Partiel | La liste filtrée peut être enregistrée et les correspondances fiables rejoignent Postes. Il manque, dans les résultats AD, une sélection multiple figée par identité et rétablie après relecture pour limiter l’export ou le relevé. | RCH-060, 097 et 126, TRV-149, `rechercher/results.js`, `rechercher/query-selection.js` |
| Préparer des vues de recherche réutilisables | Partiel | Tri, filtres et mémorisation des critères sont disponibles. Il manque des vues personnelles de colonnes par type d’objet et domaine, avec retrait réversible. | RCH-053, 054, 134 et 136, `rechercher/library.js` |
| Examiner les écarts entre deux lectures | Partiel | Ajouts, modifications et absences par empreintes sur deux relevés complets de 800 objets au maximum. Une absence peut résulter des droits ou du périmètre. | `rechercher/reconcile.js`, `synchro/snapshots.js` |
| Travailler hors connexion sur un index d’annuaire | Manquant | Aucun index local ou partagé avec reprise des collectes, suivi des déplacements et restauration par instantané. Les relevés individuels restent distincts. | `synchro/data.js`, `synchro/run.js`, `synchro/park.js` |
| Conserver et entretenir une copie locale du parc | Manquant | Pas de sauvegarde planifiée de l’index, de contrôle d’intégrité, de retour à une base antérieure ni d’aperçu de purge par famille de données. | PAR-010 à 029, PAR-031 à 036, `parametres/donnees.js` |
| Écrire puis rejouer un filtre LDAP | Partiel | Cinq exemples, onze attributs acceptés, contrôle du filtre et reprise locale. L’assistant de requêtes WAPT ne construit pas de règles LDAP visuelles. | `requetes/compose.js`, `requetes/ldap-editor.js` |
| Partager et versionner les requêtes d’annuaire | Manquant | Pas de bibliothèque partagée avec aperçu, comparaison des versions et restauration. | `requetes/library.js`, `requetes/share.js`, `requetes/preview.js` |
| Explorer le schéma et exécuter des expressions arbitraires | Hors périmètre | Le catalogue de classes, l’analyse des index et les requêtes libres LDAP et WMI sont exclus du périmètre publié. | `schema/catalog.js`, `schema/workbench.js`, `requetes/wmi.js` |

Vérifications disponibles dans [la validation des filtres](../Rust/src/directory/browse/filter.rs), [les tests de lecture](../Rust/src/directory/browse/tests.rs), [le parcours de l’arbre](../Tests/test-arbre-ad.js) et [les limites publiées](../COUVERTURE.txt).

## Lire et dépanner un compte

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Examiner les comptes à traiter | Partiel | Critères de verrouillage, activation, activité, changement obligatoire et échéances. Il manque une synthèse dédiée des urgences par unité. | `comptes/gestion.js`, `comptes/scope.js` |
| Vérifier et corriger une fiche | Partiel | Coordonnées, responsable et description consultables selon les droits. Il manque la saisie des corrections, le choix du responsable, la comparaison du brouillon à la nouvelle lecture et l’enregistrement de la fiche. | FIC-007, FIC-009 à 011, `fiche/general.js` |
| Consulter et éditer des attributs techniques | Manquant | Aucun éditeur brut avec type et cardinalité, contrôle des champs modifiables et prise en charge des valeurs binaires. | FIC-001 et 002, `fiche/attributes.js`, Écritures |
| Déverrouiller un utilisateur ou réactiver un compte | Acquis | Déverrouillage d’un utilisateur et réactivation d’un utilisateur ou d’un ordinateur, selon l’état relu. | `fiche/account.js`, `comptes/detail.js` |
| Vérifier la dernière connexion sur le domaine | Partiel | La date répliquée est approximative. Il manque la lecture à la demande du dernier accès sur chaque contrôleur, avec les réponses manquantes et l’heure la plus récente obtenue. | FIC-041 et 042, `fiche/account.js` |
| Comprendre les verrouillages successifs | Partiel | Lecture volontaire des événements 4740 sur un contrôleur, limitée à 20 résultats sur 24 heures. Il manque le choix automatique de l’émulateur PDC, l’indication d’un contrôleur de repli, les périodes longues et le rapprochement avec les refus récents. | FIC-040 et 045, `comptes/lockouts.js` |
| Changer ou réinitialiser un mot de passe | Acquis | Saisie native, changement ou réinitialisation déléguée, changement obligatoire à la prochaine ouverture de session selon le parcours. | `fiche/account.js`, `comptes/detail.js` |
| Définir les règles de génération de mots de passe | Manquant | Aucun générateur configurable avec évaluation locale des règles. | `comptes/rules.js` |
| Régler les options d’un compte | Manquant | Pas de commande pour désactiver le compte, fixer son échéance ou éditer ses options de sécurité et le profil d’un poste. L’obligation de changement de mot de passe n’est pas une commande autonome. | FIC-013 et 015 à 017, `fiche/account.js`, Écritures |
| Traiter plusieurs comptes | Manquant | Pas de sélection de comptes avec aperçu par cible, arrêt après l’opération en cours et bilan des activations, déverrouillages ou changements d’échéance. | `comptes/batch.js` |

Vérifications disponibles dans [les comptes](../Rust/src/directory/accounts.rs), [les verrouillages](../Rust/src/directory/lockouts.rs) et [les mots de passe](../Rust/src/directory/password.rs).

## Gérer les appartenances et les objets

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Lire les appartenances dans les deux sens | Partiel | Groupes et membres directs ou imbriqués, un chemin par objet indirect, six niveaux au maximum, cycles et réponses partielles signalés. Groupe principal non déduit. | `fiche/groups.js`, `fiche/members.js` |
| Expliquer le lien entre un compte et un groupe précis | Partiel | Les liens directs sont vérifiables et les chemins trouvés sont affichés. Il manque une réponse ciblée sur l’appartenance transitive, distinguant confirmation, absence et résultat indéterminé lorsque la lecture est incomplète. | FIC-021 et 027, AUD-013, `fiche/groups.js` |
| Repérer les groupes à privilèges et le groupe principal | Partiel | Les contrôles d’écriture vérifient certaines protections et le groupe principal. La fiche ne présente pas un inventaire de ces appartenances ni leur rôle dans les accès comparés. | FIC-005 et 026, TRV-195, `relations/compare.js` |
| Comparer deux comptes | Partiel | Comparaison des groupes directs de deux utilisateurs ou deux ordinateurs par chemin complet, avec relevés datés. Il manque la comparaison des chemins indirects et leur graphe. | `relations/compare.js`, `relations/graph.js` |
| Ajouter ou retirer des membres | Partiel | Une relation directe à la fois entre groupe autorisé et utilisateur ou ordinateur. La préparation de plusieurs changements avec aperçu et vérification par lien reste à couvrir. | `fiche/groups.js`, `fiche/members.js`, Écritures |
| Créer une unité d’organisation | Manquant | L’arbre permet de choisir une unité existante. La commande de création de groupe ne crée aucune unité. | FIC-020, `fiche/members.js`, Écritures |
| Déplacer un objet | Partiel | Le rangement traite les postes déjà gérés. Il manque le choix d’une nouvelle unité depuis la fiche d’un utilisateur ou directement depuis les résultats pour ce compte. | FIC-018, Écritures |
| Supprimer un objet autre qu’un groupe | Manquant | La suppression reste réservée aux groupes métier admissibles. Aucun parcours générique de suppression non récursive des autres objets avec contrôle de l’identité et double confirmation. | FIC-008, Écritures |

Vérifications disponibles dans [les appartenances](../Rust/src/directory/membership.rs), [les contrôles de protection](../Rust/src/directory/ldap/membership.rs), [les chemins imbriqués](../Rust/src/directory/browse/nested.rs) et [la suppression de groupe](../Rust/src/directory/ldap/group_lifecycle.rs).

## Contrôler les droits et la santé de l’annuaire

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Déterminer le compte et l’accès requis | Partiel | La console montre les profils retenus, le contexte Windows, les autorisations WAPT et des indications de délégation. Il manque une matrice par opération avec le compte, le droit, le transport et les ports nécessaires. | CPT-010, CPT-019 et 020, `comptes/droits.js` |
| Lire les délégations sur un objet | Partiel | Les indices d’écriture dépendent de la fiche relue. Il manque la vue détaillée du propriétaire, des bénéficiaires, des autorisations, des refus et de leur héritage. | AUD-014, 015 et 021, `fiche/rights.js` |
| Expliquer les stratégies applicables | Manquant | Aucun bilan rapprochant stratégie de mot de passe applicable, liens de stratégie de groupe et résultat réellement appliqué sur le poste. | AUD-011, 016 et 017, `audit/object.js` |
| Vérifier la santé des contrôleurs | Manquant | Pas de vue des contrôleurs avec diagnostic ciblé des services, de la réplication par partenaire et des erreurs remontées. | AUD-004 à 007, `audit/controllers.js` |
| Examiner l’historique individuel et les anomalies d’identité | Partiel | Lectures de la session et champs modifiés par identité. Il manque une chronologie intersessions et un audit des doublons d’identité sur le domaine. | `fiche/history.js`, `audit/identities.js` |

Vérifications disponibles dans [le guide des droits de la session](ANNUAIRE.md), [les contrôles LDAP](../Rust/src/directory/ldap.rs) et [le parcours des permissions](../Tests/test-permissions.js).

## Du compte au poste et au suivi

| Parcours | État | Couverture et limite | Référence |
| --- | --- | --- | --- |
| Retrouver les machines d’un utilisateur | Acquis | Liens entre comptes et observations WAPT, distinction du dernier compte connu, contrôle des ambiguïtés et retour à la sélection dans Postes. Une observation ne garantit pas une session active. | `fiche/relations.js`, `relations/subject.js` |
| Déclarer une affectation entre une personne et un poste | Manquant | Aucun registre des affectations confirmées par identité, avec historique, import réversible et résolution des contradictions entre affectation déclarée et compte observé. | REL-001 à 016 et 032 à 043, `relations/panels.js` |
| Rechercher des machines quand les observations manquent | Partiel | L’inventaire et le relevé WMI ciblé sont disponibles. Il manque la recherche de candidats sur une unité confirmée avec qualification des indices, progression et arrêt. | REL-019 à 031, `relations/subject.js` |
| Diagnostiquer un poste | Partiel | Inventaire WAPT, relevés WMI et DMI reconnus, bilan Windows volontaire, services, partages, journaux et accès LAPS selon les droits. Les sondes personnalisées et les séries de mesures historiques restent à couvrir. | `poste/inventory.js`, `poste/diagnostic.js`, `poste/readings.js` |
| Piloter une campagne de relevés par unité | Manquant | Les [vagues WAPT](CAMPAGNES.md) suivent les installations. Il manque un plan de collecte durable sur des cibles figées, avec avancement par sonde et reprise des postes restant à examiner. | TRV-109 et 249, OPE-027 à 029, `rechercher/survey-progress.js`, `operations/runs.js` |
| Constituer un dossier d’assistance | Manquant | Pas de dossier regroupant constats épinglés, procédure guidée, comparaison avant et après intervention et note de ticket réutilisable hors connexion. | `assistance/workshop.js`, `assistance/recipes.js`, `assistance/documents.js` |
| Superviser les résultats | Partiel | Widgets, rapports et présentations à partir des données WAPT. Les requêtes d’annuaire et sondes personnelles de la référence ne deviennent pas des widgets par import. | `accueil/personal-probes.js`, `accueil/refresh.js`, `requetes/board-widgets.js`, `board-transfer.js` |
| Régler la fraîcheur des collectes | Manquant | Pas de profil de relevés AD définissant par famille de données une durée de validité, une fenêtre de collecte et un plafond de lectures concurrentes. | PAR-038 à 041, `parametres/collecte.js` |
| Reprendre une intervention interrompue | Partiel | Reçus locaux protégés, contrôle de l’identité et relecture. Après un renommage confirmé, seul le déplacement restant peut être reproposé. Pas de compensation générale des écritures ni de validation manuelle documentée d’un reçu incertain. | OPE-009 et 010, OPE-022 à 026, `operations/receipts.js` |
| Expliquer un ralentissement | Partiel | Le journal permet de suivre les opérations prises en charge. La répartition des temps de réponse par famille et l’attribution des blocages de l’interface restent à couvrir. | OPE-030 à 036, `operations/stats.js` |
| Distribuer les réglages | Partiel | Fichier maître portable, paramètres compatibles et modules activables. Les bases historiques, secrets et reçus privés restent séparés de la configuration distribuable. | `parametres/configuration-distribuable.js`, `parametres/preferences.js` |
| Joindre une machine au domaine | Hors périmètre | Le renommage et le rangement d’un poste déjà géré ne réalisent aucune jonction. | Choix de périmètre du projet |

Sources WAPTEXT pour ces parcours – [relations entre comptes et postes](../Tests/test-relations.js), [diagnostic Windows](../Rust/src/ops/diagnostic.rs), [supervision](SUPERVISION.md), [reprise](../Rust/src/directory/recovery.rs), [journal](../Rust/src/directory/journal.rs) et [configuration portable](CONFIGURATION.md).

## Priorités de remplacement

1. Pour le support quotidien, comparer les accès directs et indirects de deux comptes, vérifier les dernières connexions et constituer un dossier d’intervention avec les constats avant et après action.
2. Pour les équipes qui travaillent hors connexion, définir la conservation, la purge et les droits d’accès avant de stocker un index local de l’annuaire et son historique.
3. Pour les administrateurs, afficher les prérequis par opération et préparer un aperçu par objet des changements multiples, avec refus et relecture séparés. Compléter ensuite les modèles de requêtes et leur partage.

## Vérifications avant remplacement

1. Sur une unité de recette isolée, comparer les résultats d’un compte en lecture seule et d’un compte délégué. Vérifier les dates inconnues, les échéances du compte et du mot de passe ainsi que les attributs masqués.
2. Créer un groupe d’essai vide, relire sa portée et son identité, ajouter un membre de test puis vérifier le refus de suppression. Après retrait, vérifier l’annulation de la confirmation et la relecture du groupe avant toute suppression autorisée.
3. Contrôler une modification concurrente et une réponse incertaine. Reprendre par le reçu sans rejouer l’écriture. Vérifier qu’aucune fiche personnelle ne figure dans une copie portable.
4. Rejouer les parcours reliant utilisateur, groupe et poste avec des homonymes, un relevé incomplet et une observation ancienne. Conserver les limites rencontrées dans la [recette Windows](RECETTE-WINDOWS.md).

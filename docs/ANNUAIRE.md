# Explorateur AD

Cette page détaille chaque écran. Pour accueillir une personne, préparer un départ, défaire une modification ou lire une clé BitLocker, commencez par [L’annuaire au quotidien](ANNUAIRE-AU-QUOTIDIEN.md).

L’écran **Annuaire → Explorateur AD** consulte les unités d’organisation, les conteneurs et leurs objets avec le compte d’annuaire actif. La première ouverture reste locale par défaut. Pour retrouver votre branche à la prochaine ouverture, sélectionnez-la et choisissez **Ouvrir cette unité par défaut**. La console relit alors le chemin et vérifie l’identité avant de sélectionner la branche. Contrôlez l’unité affichée si le chemin a changé. **Mémoriser cette unité** rétablit la reprise manuelle.

[Comptes et séries](COMPTES-AD.md) · [Groupes et délégations](APPARTENANCES-AD.md) · [Copies et campagnes](COPIES-AD.md) · [Limites par parcours](COUVERTURE-ANNUAIRE.md)

## Vérifier le compte utilisé

Dans **Configuration → Comptes**, contrôlez l’identité Windows de la console, son élévation et l’état du groupe Administrateurs locaux. Une appartenance filtrée par Windows peut apparaître avec le groupe inactif. Ces informations proviennent du jeton du processus local. Le diagnostic ne restitue pas la liste des groupes du jeton.

Le bouclier de la barre d’assistance mène à l’usage correspondant. Contrôlez le profil retenu pour l’annuaire, les postes distants et les mots de passe gérés. Les privilèges de la console locale ne démontrent aucune délégation sur une unité ou un compte AD.

**Droits de la session WAPT** réutilise les droits déclarés par le serveur lors du relevé. La synthèse montre jusqu’à 128 entrées reconnues, sans empreinte de certificat. Une absence de données laisse les droits indéterminés. Vérifiez le périmètre avant l’opération. La déconnexion retire cette synthèse.

Pour une réactivation ou un déverrouillage, relisez l’identité et les conséquences de la demande. **Annuler** reçoit le focus initial. L’action reste inactive jusqu’à ce que vous cochiez la vérification de la cible. Échap abandonne la décision en cours.

## Retrouver les postes d’un utilisateur

Depuis **Postes**, cliquez sur un utilisateur ou ouvrez **Vue du poste → Utilisateurs**. Chaque compte regroupe ses propres observations.

| Source | Signification |
| --- | --- |
| Session signalée par WAPT | Compte renvoyé dans la liste des utilisateurs connectés au moment du relevé |
| Dernier compte connu | Historique du poste. Une observation historique seule ne permet pas de transférer le poste |
| Console Windows · WMI | Valeur de `Win32_ComputerSystem.UserName` dans le relevé WMI disponible sur le serveur WAPT |

**Lire le relevé WMI** consulte le serveur pour un seul UUID de l’inventaire courant, sans connexion directe au poste. Un inventaire sans compte de console efface l’ancienne observation WMI. Une lecture refusée ou incohérente ne remplace aucune observation. La date affichée correspond à la source ou à l’inventaire qui l’accompagne. Vérifiez la présence de la personne avant toute assistance.

**Voir les observations** ouvre **Utilisateurs et postes** sur le compte exact. Si un filtre de sélection limite les résultats, retirez-le depuis cette vue pour consulter le reste du parc. Les liens ambigus ou discordants restent à examiner. **Rechercher dans l’annuaire** prépare la recherche pour le compte choisi. Les noms qualifiés d’un autre domaine restent sans lien. **Préparer ce poste** ouvre la préparation d’une fiche sans remplacer le lot.

## Choisir une unité

1. Dans **Configuration → Sites et codes → Entreprise**, vérifier la branche de lecture. En profil générique, choisir une OU située sous le domaine Windows actif. Si le profil vient de changer, rouvrir l’application.
2. Dans **Explorateur AD**, utiliser **Charger les sous-unités** pour lire le premier niveau. Les lignes marquées **OU** sont des unités d’organisation. **CN** désigne ici un conteneur.
3. Déplier un niveau avec la flèche. Le premier dépliage lit uniquement ses enfants directs. Replier puis rouvrir le même niveau réutilise le dernier relevé. Le nombre à droite compte les enfants lus. Un signe **+** signale une réponse partielle.
4. Cliquer sur le nom pour choisir le périmètre. La sélection est indépendante du dépliage. Le fil d’Ariane permet de remonter aux parents. **Épingler cette unité** ajoute un raccourci de session au-dessus de l’arbre.
5. Ouvrir **Chemin LDAP** pour vérifier ou sélectionner le nom distinctif complet. L’application conserve le chemin renvoyé par l’annuaire, y compris les virgules protégées et les octets UTF-8 échappés.

Le filtre de l’arbre porte sur toutes les branches déjà lues, même repliées. Il ignore la casse et les accents français usuels et conserve les parents utiles. Il ne consulte pas l’annuaire. Une unité absente du filtre peut encore exister sous une branche jamais ouverte.

## Chercher des objets

**Rechercher** utilise un nom, un compte ou une adresse DNS. La correspondance exacte est proposée par défaut. **Commence par** demande au moins deux caractères. **Afficher le contenu** liste les objets du type choisi sans appliquer le nom saisi. Cocher **Inclure les sous-unités** pour étendre la lecture aux descendants de la sélection.

**Actualiser cette branche** relit les enfants directs. **Actualiser** dans la liste des objets rejoue la recherche. Un changement de GUID au même emplacement retire les anciennes sous-branches et leurs favoris. Une erreur de lecture laisse le dernier arbre en place. Vérifier le message de statut avant d’en tirer une conclusion.

| Commande dans l’arbre | Effet |
| --- | --- |
| ↑ et ↓ | Déplacer le focus entre les lignes visibles |
| → | Ouvrir le niveau ou viser son premier enfant visible |
| ← | Replier le niveau ou remonter vers un parent visible |
| Début et Fin | Atteindre la première ou la dernière ligne affichée |
| Entrée ou Espace | Choisir le périmètre de recherche |
| F5 | Actualiser la branche sélectionnée |

## Travailler sur une sélection

1. Choisissez une unité dans l’arbre. Sous **Unité de travail**, mémorisez-la pour la reprendre depuis **Espace local**. À la reprise, WAPTEXT relit le chemin et vérifie le GUID. Une unité recréée au même emplacement est refusée. La préférence ne change pas le périmètre défini dans le profil.
2. Choisissez le type d’objet, puis lancez la recherche. En mode exact, saisissez `guid:` suivi de l’identifiant complet ou `sid:` suivi du SID du domaine et de l’objet. Vous pouvez aussi coller le nom distinctif complet de l’objet, avec ou sans `dn:`. L’unité et le type choisis continuent de borner la recherche. Cochez **Inclure les sous-unités** pour atteindre un descendant. Les identifiants complets exigent le mode exact.
3. Affinez les critères et cochez des lignes, une page ou les résultats. La sélection conserve jusqu’à 100 identités et signale les lignes masquées par le filtre. Pour limiter un relevé aux lignes cochées, activez la vue de la sélection puis contrôlez le nombre de résultats. L’export de sélection et les commandes portant sur les résultats visibles ont des périmètres différents.
4. Adaptez les colonnes au type recherché. Dans **Colonnes**, saisissez un nom avant **Appliquer et mémoriser** pour conserver jusqu’à 20 vues par type. Sans nom, vous réglez seulement les colonnes courantes. **Charger mes vues sur ce poste** relit la liste si une autre fenêtre l’a modifiée. La dernière suppression de chaque type est réversible. Les vues restent dans le profil Windows. Vérifiez la synthèse des comptes à traiter. Un même compte peut présenter plusieurs alertes.
5. Préparez une [série guidée](COMPTES-AD.md) de réactivation, de déverrouillage, de désactivation, de réglage d’échéance ou de changement de mot de passe obligatoire. La console relit la fiche avant chaque confirmation. Passez une ligne en cas de doute. Après un arrêt volontaire, reprenez les comptes non traités depuis le bilan. Une action déjà envoyée reste engagée. Un résultat incertain bloque la reprise directe. Pour préparer une fermeture de la fenêtre, consultez [la reprise des identités restantes](COMPTES-AD.md#reprendre-après-fermeture).

**Exporter le bilan AD** produit deux diapositives en HTML autonome, PDF ou PowerPoint. Les compteurs portent sur les résultats filtrés de toutes les pages. Le bilan signale les lectures partielles ou historiques. Il n’exporte ni noms, ni chemins, ni identifiants. De petits effectifs peuvent suffire à reconnaître une personne. Vérifiez le périmètre avant diffusion.

## Intervenir sur une fiche

Depuis **Lire la fiche et les groupes**, consultez les droits indiqués par le serveur. Une valeur inconnue n’accorde aucun droit. Pour une correction, ouvrez **Corriger la fiche**, sélectionnez le champ puis dépliez **Attribut sélectionné** pour consulter son nom LDAP, sa syntaxe, sa limite et la valeur relevée. Pour préparer plusieurs corrections, ouvrez **Corriger plusieurs champs** et comparez le tableau avant/après. Chaque confirmation porte sur un seul champ. Pour retirer une valeur autorisée, laissez la saisie vide et cochez la case d’effacement.

Pour consulter un champ technique sans rien modifier, ouvrez **Relire un champ technique**. Le résultat distingue une valeur absente, une valeur que votre compte ne peut pas lire et un champ que cet annuaire ne définit pas. Sur un compte, **Actions possibles sur ce compte** indique ce que l’état relu permet et la cause d’un blocage. Voir [la lecture ciblée](COMPTES-AD.md#relire-un-champ-technique-sans-le-modifier) et [les actions possibles](COMPTES-AD.md#savoir-quelles-actions-sont-possibles).

**Vérifier la correction** relit l’objet. Comparez l’ancienne et la nouvelle valeur. Les contrôles portent sur l’identité, la délégation annoncée, les protections et la révision relue. Utilisez l’identifiant demandé dans la confirmation. Si la fiche a changé, recommencez la préparation après vérification. La liste se limite aux attributs proposés pour le type d’objet. Elle exclut les écritures libres et les données binaires.

- **Désactivation** peut interrompre des services et bloquer de nouvelles connexions. Les sessions ouvertes peuvent rester actives.
- **Échéance** indique le dernier jour d’accès inclus en UTC. Repousser ou retirer une échéance peut redonner accès au compte.
- **Changement obligatoire** intervient à la prochaine connexion. Vérifiez les conditions d’accès à distance. Le générateur de 16 à 64 caractères avec symboles facultatifs est disponible dans la fenêtre Windows de réinitialisation. **Mémoriser les règles** conserve la longueur et le choix des symboles dans le profil Windows. L’indice de composition est indicatif. La stratégie du domaine peut refuser la proposition. L’affichage temporaire disparaît après huit secondes, à la modification ou à la perte d’activation.
- **Déplacement** d’un utilisateur exige une destination déjà chargée et contrôlée. Comparez l’ancienne et la nouvelle branche. Les règles et autorisations héritées peuvent changer. Laissez le nom commun vide pour le conserver ou indiquez le nouveau CN à utiliser lors du déplacement. Vérifiez le chemin complet. L’identifiant de connexion reste inchangé.

Une liste de groupes ou de membres peut être masquée à votre compte. La fiche l’annonce sous le titre de la liste et les opérations qui en dépendent restent bloquées. Voir [distinguer une liste vide d’une liste masquée](APPARTENANCES-AD.md#distinguer-une-liste-vide-dune-liste-masquée).

La fiche d’un groupe ordinaire offre aussi **Déplacer le groupe**. Vérifiez les membres et le type avant de choisir la nouvelle unité. Le [guide des interventions](COMPTES-AD.md) détaille les restrictions et le retrait définitif sur diagnostic.

### Créer une unité et annuler une création récente

Sélectionnez l’unité parente gérée, saisissez le nom de la nouvelle unité et vérifiez la création. Contrôlez le nom et le parent avant confirmation. Actualisez le parent pour vérifier le résultat.

Le nom peut contenir des accents, une virgule ou un signe plus. La console échappe ces caractères dans le chemin et vérifie le nom littéral après création. Ne saisissez pas de chemin LDAP dans le champ du nom.

En cas d’erreur, sélectionnez l’unité créée. Si besoin, ouvrez d’abord **Relevés et interventions** pour charger le reçu. L’annulation exige une création vérifiée, le même profil et un délai de moins de deux heures. La console contrôle les identités de l’unité et du parent, le contrôleur, la révision, les protections, les enfants et les liens visibles. Toute incertitude sur ces contrôles bloque la préparation. La suppression cible uniquement la feuille par son GUID. Elle ne s’étend ni aux descendants, ni aux comptes, ni aux ordinateurs.

**Attention aux modifications concurrentes.** La dernière lecture et la suppression sont deux opérations LDAP distinctes. Une autre console peut intervenir entre les deux. Réservez ce parcours à la correction immédiate d’une création. En cas d’interruption ou d’état incertain, contrôlez d’abord le reçu et la branche. Un visa manuel date votre constat et laisse le résultat technique inchangé.

## Performance de la session

Ouvrez **Explorateur AD → Historique → Performance de la session**. La console regroupe les 256 dernières commandes de l’annuaire. Une durée totale élevée accompagnée d’une attente importante invite à vérifier le délai des appels natifs. Le temps passé à confirmer une action peut aussi contribuer à la durée. Les volumes représentent les octets du JSON de lecture projeté, sans en-têtes réseau ni données du profil local.

**Exporter les mesures** produit un tableau agrégé, sans cible, identifiant, contenu des réponses ni texte d’erreur. **Effacer les mesures** laisse les fiches et les reçus en place. La désactivation de cette option arrête le relevé et efface les mesures de session lors de la prochaine commande annuaire.

### Retrait définitif d’un objet

Consultez [les conditions de retrait](COMPTES-AD.md) avant de préparer une suppression. L’annulation d’une création récente garde son reçu et son propre circuit. Une suppression de compte AD laisse l’inventaire WAPT en place.

## Diagnostic des contrôleurs

Ouvrez **État des contrôleurs** pour comparer les états de synchronisation et de catalogue global, la durée de lecture et les écarts d’horloge. Les contrôleurs sont fournis par [le localisateur Windows](https://learn.microsoft.com/en-us/windows/win32/api/dsgetdc/nf-dsgetdc-dsgetdcopenw). La console accepte uniquement des sources du domaine courant, dans la limite de 16. Une lecture lente ne renseigne pas sur la réplication entre partenaires.

### Lire les services et la réplication

1. Dans **État des contrôleurs**, lancez la lecture initiale. Seules les sources disponibles du domaine courant sont proposées.
2. Cochez entre un et dix contrôleurs. La sélection est valable deux minutes et ne survit pas à une nouvelle lecture. Vérifiez le profil Annuaire et confirmez la lecture. **Contrôler la sélection** vérifie de nouveau le périmètre.
3. Examinez les états de NTDS, Netlogon, Kdc, DNS, DFSR et W32Time. Le gestionnaire de services Windows est ouvert en consultation. Un accès refusé ou un état inconnu ne prouve pas une panne.
4. Dans le tableau de réplication entrante, vérifiez le dernier succès, la dernière tentative, les échecs consécutifs et le code Windows. L’API [DsReplicaGetInfoW](https://learn.microsoft.com/en-us/windows/win32/api/ntdsapi/nf-ntdsapi-dsreplicagetinfow) est utilisée pour la partition du domaine. Les autres partitions ne sont pas mesurées. Aucun service n’est redémarré et aucune réplication n’est déclenchée.

La console contrôle le délai et l’annulation entre les appels. Un appel Windows déjà engagé peut dépasser le délai. En cas d’accès indisponible, la comparaison ci-dessous reste utilisable.

### Comparer un constat de réplication ou de services

Après la lecture, dépliez **Comparer un constat de réplication ou de services**. Indiquez la date réelle de l’observation. Collez un tableau JSON de 256 lignes au plus, limité à 65 536 octets. Utilisez les noms DNS complets des contrôleurs déjà présents dans le relevé Windows. Cet exemple est fictif.

```json
[
  {"Server":"dc1.example.invalid","Partner":"dc2.example.invalid","Partition":"DC=example,DC=invalid","LastReplicationResult":0,"ConsecutiveReplicationFailures":0},
  {"MachineName":"dc1.example.invalid","Name":"Netlogon","Status":"Running"}
]
```

La première ligne représente un couple partenaire et partition issu d’un [relevé de réplication](https://learn.microsoft.com/en-us/powershell/module/activedirectory/get-adreplicationpartnermetadata). Un résultat non nul ou des échecs consécutifs appellent une vérification. La seconde ligne porte l’[état textuel d’un service Windows](https://learn.microsoft.com/en-us/dotnet/api/system.serviceprocess.servicecontrollerstatus). Les services acceptés sont NTDS, Netlogon, KDC, DFSR, DNS et W32Time. Vérifiez le rôle attendu avant de conclure à une panne.

**Relire les contrôleurs et comparer** actualise les sources fournies par Windows. Les noms collés ne déterminent jamais les cibles de lecture. Les doublons, les champs supplémentaires, une date future ou une source étrangère bloquent le rapprochement. Le constat temporaire reste distinct des résultats de la lecture directe.

### Dernière connexion

Sur une fiche utilisateur relue, choisissez **Vérifier la dernière connexion**. La [date de connexion locale au contrôleur](https://learn.microsoft.com/en-us/windows/win32/ad/attributes) peut différer d’une source à l’autre. La console retient la plus récente après contrôle de l’identité. Une source indisponible ou une liste tronquée laisse une incertitude sur le résultat.

La stratégie de mot de passe de l’utilisateur est distinguée de la référence du domaine. Les liens de stratégie sont examinés en remontant jusqu’à six unités du périmètre. Vérifiez le résultat effectif sur le poste concerné.

## Distribuer la bibliothèque

1. Dans le filtre LDAP, choisissez **Comparer avant lecture**. L’aperçu indique le périmètre, le type et l’expression proposée, à côté du dernier résultat. Seul **Rechercher avec LDAP** lance la requête.
2. Ouvrez **Espace local → Filtres LDAP → Partager la bibliothèque et les réglages**. Vérifiez le contenu puis choisissez **Enregistrer le fichier JSON vérifié**. Les titres, noms de vues et valeurs des filtres peuvent être confidentiels.
3. Sur la console de destination, utilisez **Comparer un fichier JSON**. Les filtres reçus plus récents s’ajoutent à l’historique. En cas de conflit à version égale, le filtre local reste actif. Les vues portant le même nom sont conservées et les cadences proposées apparaissent dans l’aperçu. Confirmez après relecture.

Seules les versions actives des filtres sont transmises, avec les vues nommées et les cadences enregistrées. Les résultats, reçus, comptes de connexion, affectations et unités de travail restent dans le profil Windows. Une fusion qui dépasserait les limites locales est refusée.

Pour vérifier régulièrement une diffusion, choisissez **Suivre un fichier partagé** dans la bibliothèque. La console compare le fichier sélectionné à chaque ouverture de **Filtres LDAP** pendant cette session. Utilisez un fichier de confiance sur un lecteur autorisé. Le chemin n’est jamais transmis à la page ni enregistré dans la configuration. Si le fichier est indisponible, vous conservez les versions locales. Si son contenu ou votre espace local a changé après l’aperçu, recommencez la comparaison. **Arrêter le suivi** conserve les imports confirmés.

## Espace local

| Besoin | Parcours |
| --- | --- |
| Relire des objets hors connexion | Dans les résultats, **Conserver hors connexion** enregistre jusqu’à 2 000 lignes filtrées. Les trois dernières copies sont conservées. Recherchez un nom ou un GUID. **Relire dans l’annuaire** vérifie l’identité avant de revenir à une fiche active. |
| Comparer ou restaurer | **Écarts** contrôle les changements de chemin et les doublons possibles. Dans **Hors connexion**, ouvrez les versions précédentes pour remettre une copie en tête. L’annuaire reste inchangé. |
| Relire un lot | **Préparer une collecte** fige les cibles sans les interroger. Lancez chaque étape dans **Collecte**. Une cible différée rejoint les réponses à vérifier. Les six campagnes possibles restent disponibles après fermeture. [Reprendre une campagne](COPIES-AD.md#reprendre-une-campagne). |
| Déclarer une affectation | Conservez une copie des comptes et des postes. Dans **Affectations**, indiquez les deux identités ou collez une paire par ligne, séparée par un point-virgule. Utilisez le GUID en cas d’homonymie. Comparez avant confirmation. Les observations WAPT restent distinctes de la déclaration. [Transférer les liens par GUID](COPIES-AD.md#échanger-les-affectations-entre-deux-consoles). |
| Construire un compte rendu | Épinglez une fiche détaillée avant l’intervention, ajoutez des notes sans secret puis épinglez la même identité après relecture. **Assistance** compare les observations par GUID. Relisez le texte avant copie. Le dossier contient au maximum 50 entrées. |
| Retrouver un filtre | Dans le filtre LDAP, utilisez **Construire un filtre** puis **Préparer le filtre**. Vérifiez l’expression et l’unité avant exécution. Dans **Filtres LDAP**, donnez un même titre aux révisions successives, comparez puis confirmez. La bibliothèque conserve les 40 dernières versions. Charger un modèle ne lance aucune recherche. |
| Régler la collecte | Dans **Entretien**, définissez la fraîcheur des copies, de 1 à 720 heures, la taille d’étape, de 1 à 20 lectures, et la plage autorisée en UTC. La collecte est manuelle. Les mesures portent sur les 500 dernières lectures enregistrées. |

Les données de travail sont protégées par Windows dans le profil courant, séparées par compte et périmètre. La limite est de 4 Mio avant protection. Ces données restent hors du fichier maître et du ZIP portable. **Entretien** permet une purge par rubrique après aperçu et confirmation. Retirer les copies ne retire pas les affectations, les constats et les campagnes conservés dans les autres rubriques. Le journal des interventions suit ses propres règles de conservation.


### Recenser une branche

Choisissez une unité sous la racine du profil. Dans **Hors connexion → Recenser une unité et ses sous-unités**, vérifiez le point de départ, puis cliquez sur **Lire la première unité**. Chaque clic sur **Lire la suite** traite une unité supplémentaire. Pour reprendre après fermeture, resélectionnez la même unité de départ. La console contrôle son identité avant de continuer.

Le recensement accepte jusqu’à 64 unités, départ compris, et 2 000 objets uniques dans les limites de l’espace local. Le détail signale les branches ignorées, réponses incomplètes, doublons et dépassements de plafond. Classez le résultat comme copie après vérification. Un relevé partiel ne permet pas de déduire qu’un objet a disparu.

### Suivre une intervention

Dans **Procédures**, démarrez un suivi à partir d’un modèle existant ou préparez le vôtre. Décrivez le diagnostic, l’intervention et le contrôle en douze étapes au maximum. La bibliothèque conserve vingt versions de modèles, tous titres confondus. Jusqu’à dix suivis peuvent coexister. En cas de saturation, terminez un suivi et relisez le remplacement proposé avant de confirmer.

Ouvrez le suivi voulu puis relisez la fiche et épinglez le constat initial. Après l’intervention autorisée, relisez la même identité et ajoutez le constat final. Les listes de groupes incomplètes sont signalées. Elles ne suffisent pas à établir un retrait. Une modification dans une autre fenêtre impose de rouvrir le dossier. Vérifiez le compte rendu dans **Assistance** avant de le copier. Écartez tout secret de vos notes.

### Partager un filtre

Dans **Filtres LDAP**, dépliez la version voulue et cliquez sur **Préparer le partage**. Vérifiez le titre et les valeurs de l’expression, susceptibles de contenir des informations internes. Le document exclut les résultats, le profil et l’unité de recherche. Transmettez-le seulement par un canal autorisé.

Dans **Importer un filtre partagé**, collez le document puis cliquez sur **Comparer avant import**. Un conflit de numéro propose une nouvelle version locale. Relisez la comparaison et confirmez. Le filtre reste inactif jusqu’à sa préparation puis son lancement explicite dans l’explorateur.

### Sauvegarder et restaurer l’espace

Dans **Entretien**, choisissez **Créer une sauvegarde** puis confirmez. Vous pouvez aussi activer la sauvegarde périodique. Elle vérifie l’échéance lors de la réouverture de l’espace ou du premier enregistrement admissible, selon une cadence de 1 à 30 jours UTC. Elle ne lance aucun service. Le réglage de conservation accepte de 1 à 30 sauvegardes. La réduction peut être appliquée après vérification des copies et confirmation.

Pour revenir à une révision, actualisez la liste et choisissez **Préparer la restauration**. Contrôlez la date, la révision et le compte. La confirmation remplace tout l’espace local, réglages compris, après sauvegarde de protection de l’état courant. Rouvrez l’espace dans les autres fenêtres. Le serveur, les objets AD, les reçus indépendants et le fichier maître portable restent inchangés.

Pour comparer un index externe, consultez le [format de migration hors ligne](MIGRATION-HORS-LIGNE.md). Les lots importés restent séparés des copies et des cibles de travail. Pour afficher les mesures de l’annuaire et de l’inventaire dans un même tableau, suivez le [guide de supervision](SUPERVISION.md#mesures-de-lannuaire-et-sondes).

## Combiner les critères et reprendre une recherche

Après **Afficher le contenu** ou **Rechercher**, ouvrez **Combiner les critères**. Chaque résultat doit satisfaire toutes les conditions. Pour retrouver les postes à examiner, associez par exemple un état de compte, une ancienneté de connexion et une absence de correspondance WAPT. Chargez d’abord le parc pour le dernier critère. Un poste ambigu, un parc non chargé et une date inconnue sont des cas distincts. Les filtres travaillent sur les lignes reçues. Une liste partielle ne permet pas de conclure à l’absence d’un objet.

**Mémoriser la recherche** conserve les critères et un repère de page. Dans **Relevés et interventions**, choisissez **Relire et reprendre**. Après contrôle de l’unité, la console relance la requête et rejoint la page contenant le premier objet précédemment visible grâce à son identifiant permanent (GUID). Si cet objet manque, elle revient en première page. Elle ne conserve aucun curseur LDAP.

Pour un relevé complet de 800 objets au maximum, la console peut conserver des empreintes des lignes. Une nouvelle lecture complète donne le nombre d’ajouts, de modifications et d’absences dans la recherche. Un changement de droits ou de branche peut expliquer une absence. Aucun objet n’est supprimé.

## Comprendre l’état d’un utilisateur

Le filtre de la liste distingue les comptes verrouillés, les mots de passe expirés, les changements obligatoires et les comptes expirés ou arrivant à échéance sous 14 jours. La fiche affiche les dates disponibles en UTC. Les états absents restent indéterminés.

- La [date d’expiration du compte](https://learn.microsoft.com/en-us/windows/win32/adschema/a-accountexpires) est indépendante de celle du mot de passe. Les deux valeurs spéciales de non-expiration du compte sont reconnues.
- La [dernière modification du mot de passe](https://learn.microsoft.com/en-us/windows/win32/adschema/a-pwdlastset) et l’option de non-expiration permettent de reconnaître une obligation de changement à la prochaine connexion.
- La [dernière connexion répliquée](https://learn.microsoft.com/en-us/windows/win32/adschema/a-lastlogontimestamp) est approximative. Elle ne permet pas d’identifier un poste actif.

Dans **Combiner les critères**, choisissez **Mot de passe utilisateur → Expiration sous 14 jours** pour préparer les rappels. La console distingue [l’échéance calculée](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-adts/f9e9b7e2-c7ac-4db6-ba38-71d9696981e9) de l’expiration du compte. Le critère **Dernière connexion AD de l’utilisateur** sépare les connexions récentes, les seuils de 30, 90 et 180 jours et les dates inconnues. Une date manquante reste hors des seuils d’inactivité.

Ouvrez la fiche détaillée pour voir les coordonnées professionnelles disponibles, la fonction et le responsable. Lorsque le responsable est accessible dans le périmètre, son lien permet de retrouver sa fiche. **Historique de cette session** réunit les résultats datés de même type et de même GUID. La colonne **Évolution** signale les champs différents entre deux lectures disponibles. Un objet absent d’une recherche peut avoir changé de nom, de branche ou de visibilité. Ce tableau ne reconstitue pas les événements survenus entre deux lectures.

### Examiner les verrouillages

Sur une fiche utilisateur relue, choisissez **Lire les verrouillages récents**. La console fait une nouvelle vérification du compte puis recherche les [événements 4740](https://learn.microsoft.com/en-us/previous-versions/windows/it-pro/windows-10/security/threat-protection/auditing/event-4740) de son identifiant de sécurité sur le contrôleur interrogé. La lecture privilégie le PDC identifié et signale le contrôleur utilisé. Choisissez une période de 24 heures, 3, 7 ou 30 jours. La liste contient jusqu’à 20 événements avec la date UTC et le poste appelant lorsqu’il est connu. Ce nom donne une piste de diagnostic. Vérifiez séparément la session observée dans WAPT.

Pour chaque verrouillage, la console rapproche les [échecs de préauthentification Kerberos 4771](https://learn.microsoft.com/en-us/windows/security/threat-protection/auditing/event-4771) des cinq minutes précédentes, dans la période lue. Elle vérifie le même identifiant de sécurité sur la même source. Au plus 100 échecs sont examinés. Une lecture partielle est signalée. La [date du dernier refus de mot de passe](https://learn.microsoft.com/en-us/windows/win32/adschema/a-badpasswordtime) est propre au contrôleur. Vérifiez la chronologie avant de conclure sur la cause.

Kerberos et la lecture à distance du journal Sécurité sont nécessaires. Un refus est signalé séparément. Une réponse vide concerne ce seul contrôleur et la période lue. La console n’exporte ni le journal brut ni les événements avec la fiche mémorisée.

### Suivre les appartenances

Cliquez sur **Lire les groupes imbriqués** depuis une fiche relue. Sur un groupe, **Lire les membres imbriqués** parcourt les liens dans l’autre sens. Dépliez un résultat indirect pour voir le chemin. La console affiche un chemin par objet indirect, signale les cycles et précise quand la lecture est partielle. Les lectures restent dans le périmètre du compte.

Les relations sont lues par tranches de 500. Un parcours est limité à six niveaux, 128 lectures, 2 048 relations, 512 chemins et 512 Kio. S’il est complet, la console relit ensuite les autorisations des objets sans lien visible, pendant dix secondes environ. Ces lectures s’ajoutent au total affiché. Pour poursuivre un parcours limité, ouvrez un groupe intermédiaire. Le groupe principal peut être retrouvé séparément si son identité est lisible. Les repères de privilèges et les chemins ne calculent pas les droits effectifs. Utilisez **Appartenance à un groupe précis** pour contrôler une relation. Si le parcours est incomplet, une absence reste indéterminée.

## Comparer deux fiches

Ouvrez **Lire la fiche et les groupes**, puis **Comparer les groupes directs → Définir comme référence A**. Ouvrez le détail d’un autre utilisateur ou d’un autre ordinateur du même type. Le comparatif distingue les groupes communs et ceux visibles d’un seul côté. Les groupes homonymes sont distingués par leur chemin complet. Une vue partielle impose de vérifier les différences dans l’annuaire.

Le lien d’un membre ou d’un groupe vérifie le chemin exact dans son unité parente. Le comparatif reste disponible dans l’onglet **Comparer les groupes**. Il ne modifie aucune appartenance et ne calcule pas les droits effectifs.

Pour comparer les groupes indirects, relisez les deux identités depuis le comparatif et examinez les chemins trouvés. Une lecture partielle impose de vérifier les différences.

Pour reprendre la comparaison un autre jour, cliquez sur **Conserver pour comparaison** dans la fiche. Dans **Relevés et interventions**, utilisez **Placer en A** et **Placer en B**. La date de chaque relevé permet de distinguer la photographie enregistrée de la fiche en cours. **Vérifier la fiche** relit l’objet par GUID. Un homonyme recréé avec un autre identifiant ne le remplace pas.

## Rechercher avec un filtre LDAP

1. Choisissez une unité dans l’arbre. Sélectionnez le type d’objet et, si nécessaire, **Inclure les sous-unités**.
2. Ouvrez **Filtre LDAP avancé**. Choisissez l’un des cinq exemples ou saisissez une expression. Le choix de l’exemple remplit le champ sans interroger le serveur.
3. Cliquez sur **Rechercher avec LDAP** ou appuyez sur **Ctrl + Entrée** dans le champ. Ce mode utilise l’expression à la place du critère de nom. Le bouton **Rechercher** conserve la recherche ordinaire par nom.
4. Filtrez les résultats, ouvrez une fiche ou envoyez les correspondances à **Postes**. **Mémoriser la recherche** conserve localement le filtre et son unité. Le type sélectionné reste actif, même avec un exemple. Si un exemple de postes ne renvoie rien, vérifiez que le type est **Postes** ou **Tous les objets**. Les termes peuvent identifier des personnes. Gardez ces relevés sur le poste du technicien.

| Besoin | Filtre |
| --- | --- |
| Postes dont le nom commence par PC- | `(&(objectCategory=computer)(name=PC-*))` |
| Groupes sans nom d’affichage | `(&(objectCategory=group)(!(displayName=*)))` |
| Objets dont le service ou le bureau contient « atelier » | `(\|(department=*atelier*)(physicalDeliveryOfficeName=*atelier*))` |

La console reconstruit le filtre selon un sous-ensemble de la [syntaxe LDAP](https://www.rfc-editor.org/rfc/rfc4515.html) utilisable en [recherche AD](https://learn.microsoft.com/en-us/windows/win32/adsi/search-filter-syntax). **Attributs et syntaxe** donne les 11 attributs admis. Sont pris en charge l’égalité, la présence, les sous-chaînes, ET, OU et NON. Limites de 1 024 octets après échappement, six niveaux, seize conditions et trente-deux expressions. La racine, la projection des résultats et le serveur restent imposés. Une expression refusée ne déclenche aucune requête.

### Catalogue des propriétés de lecture

**Rechercher** teste le texte sur cinq propriétés. **Rechercher avec LDAP** permet de choisir exactement lesquelles. **Combiner les critères** affine les lignes déjà reçues. Ce dernier filtre ne peut pas retrouver les objets qui n’ont pas été renvoyés par le serveur.

| Propriété | Valeur recherchée | Incluse dans Rechercher | Exemple |
| --- | --- | --- | --- |
| `name` | Nom de l’objet | Oui | `(name=Client01)` |
| `cn` | Nom commun | Non | `(cn=Exemple)` |
| `displayName` | Nom affiché | Oui | `(displayName=*Atelier*)` |
| `sAMAccountName` | Identifiant Windows | Oui | `(sAMAccountName=exemple)` |
| `userPrincipalName` | Identifiant de connexion complet | Oui | `(userPrincipalName=exemple@example.invalid)` |
| `dNSHostName` | Nom DNS du poste | Oui | `(dNSHostName=client01.example.invalid)` |
| `operatingSystem` | Système déclaré | Non | `(operatingSystem=Windows*)` |
| `department` | Service | Non | `(department=Atelier)` |
| `physicalDeliveryOfficeName` | Bureau | Non | `(physicalDeliveryOfficeName=Aile Est)` |
| `objectCategory` | Catégorie de l’objet | Non | `(objectCategory=computer)` |
| `objectClass` | Classe de l’objet | Non | `(objectClass=group)` |

### Correspondances avec le constructeur

Choisissez les attributs et opérateurs dans **Construire un filtre**. Les huit conditions possibles partagent une même combinaison. **Préparer le filtre** remplit l’éditeur sans envoyer de requête. Dans la valeur, saisissez l’étoile uniquement si vous cherchez une étoile littérale. L’opérateur ajoute les jokers nécessaires.

| Choix | Expression préparée |
| --- | --- |
| Est égal à | `(department=Atelier)` |
| Commence par | `(department=Atel*)` |
| Contient | `(department=*tel*)` |
| Est différent de | `(!(department=Atelier))` |
| Est renseigné | `(department=*)` |
| Est absent | `(!(department=*))` |
| Toutes les conditions | `(&(department=Atelier)(name=Ex*))` |
| Une condition au moins | `(\|(department=Atelier)(name=Ex*))` |

Pour demander un service **renseigné et différent** d’une valeur, combinez les deux conditions. Vérifiez le type d’objet et l’unité avant de lancer une recherche. Un filtre sur la catégorie ne remplace pas le choix du type dans le formulaire.


## Créer un groupe

1. Dans **Annuaire → Explorateur AD**, choisissez une unité d’organisation du périmètre actif. Ouvrez **Créer un groupe dans cette unité** et contrôlez le chemin. Les conteneurs ordinaires et la racine du domaine sont exclus.
2. Saisissez un nom et un identifiant Windows de 64 caractères au maximum chacun. Pour l’identifiant, utilisez des lettres, des chiffres, des tirets, des traits de soulignement ou des points. Ajoutez si besoin une description de 256 caractères au maximum. Choisissez la portée globale, locale au domaine ou universelle et la catégorie sécurité ou distribution.
3. Cliquez sur **Vérifier avant création**. La console contrôle l’unité, la [délégation de création](https://learn.microsoft.com/en-us/windows/win32/adschema/a-allowedchildclasseseffective), le nom dans l’unité et l’identifiant dans le périmètre géré. À cette étape, vous pouvez encore annuler sans écriture.
4. Relisez le chemin complet, le type et l’identifiant. Choisissez **Créer le groupe…** et confirmez. La [création](https://learn.microsoft.com/en-us/windows/win32/ad/creating-groups-in-a-domain) ne comporte aucun membre. Après relecture, la console tente d’ouvrir la fiche par son identifiant unique. Utilisez ensuite [les appartenances directes](#modifier-une-appartenance-directe).

## Supprimer un groupe vide

1. Ouvrez la fiche détaillée du groupe. Examinez les membres et les groupes parents. Contrôlez également les droits sur les partages, les applications et les autres ressources, qui ne figurent pas dans ces listes. **Recréer un groupe portant le même nom ne rétablit pas ses droits.**
2. Cliquez sur **Vérifier avant suppression**. La console refuse les groupes protégés ou réservés, les liens visibles, les références de groupe principal détectées et les protections de suppression illisibles. Les vérifications dépendent du périmètre et des droits de lecture du compte.
3. Relisez le chemin et la catégorie. Choisissez **Supprimer le groupe…**, recopiez l’identifiant Windows exactement, majuscules comprises, puis cochez la confirmation des conséquences. **Annuler** ferme la demande sans suppression.
4. La console contrôle de nouveau l’unité, l’identité du groupe, [l’instance du contrôleur et la révision](https://learn.microsoft.com/en-us/windows/win32/ad/polling-for-changes-using-usnchanged). Elle demande la [suppression d’un seul objet](https://learn.microsoft.com/en-us/windows/win32/api/winldap/nf-winldap-ldap_delete_sw) par GUID, sans effacement récursif ni changement des protections. Elle vérifie ensuite l’absence du GUID et du nom dans le périmètre contrôlé.

Pour les deux opérations, l’aperçu expire après deux minutes. Une navigation ou un changement d’identité peut aussi l’invalider. Chaque confirmation est utilisable une seule fois. La relecture et l’écriture restent deux étapes distinctes. Une intervention simultanée peut encore modifier l’objet entre elles. Après une coupure ou un résultat **À vérifier**, consultez le reçu et relisez l’unité avant toute décision. La console ne renvoie pas la commande automatiquement.

## Modifier une appartenance directe

Ouvrez **Lire la fiche et les groupes**. Utilisez l’un des parcours suivants.

- Sur un utilisateur ou un poste, ouvrez **Gérer les groupes directs**, saisissez le nom exact du groupe et cliquez sur **Vérifier le lien**.
- Sur un groupe, ouvrez **Gérer les membres directs**, sélectionnez **Utilisateur** ou **Poste**, puis indiquez le nom ou le compte exact.
- Pour un lien déjà visible, **Préparer le retrait** reprend le chemin de la ligne.

Comparez le nom, l’identifiant et le chemin des deux objets. La recherche d’un correspondant couvre le périmètre géré. Les homonymes exigent une recherche plus précise. La console vérifie le lien directement auprès de l’annuaire, y compris si la liste des membres est vide ou tronquée. Elle propose une seule action. **Ajouter au groupe** peut accorder des accès et **Retirer du groupe** peut en faire perdre. Contrôlez les conséquences métier avant de confirmer.

Le contrôleur relit les objets et le lien, puis ajoute ou retire une seule valeur de `member`. Il vérifie le résultat sur la même connexion. Les [GUID](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-adts/92a54869-38d7-4e71-a3be-5f67a0dcdd7e) empêchent qu’un homonyme reprenne la cible. Un autre outil peut encore modifier les objets entre deux lectures. En cas de doute, utilisez **Relevés et interventions → Vérifier la fiche** après réplication. Cette vérification recherche les deux identités et ne rejoue aucune écriture.

La modification requiert une délégation visible sur [member](https://learn.microsoft.com/en-us/windows/win32/adschema/a-allowedattributeseffective). Elle concerne les groupes métier globaux, locaux au domaine ou universels qui n’appartiennent à aucun autre groupe. Si votre compte ne peut pas lire les groupes parents, la modification est refusée. La console exclut les groupes intégrés ou protégés, l’ajout de groupes et le changement de groupe principal. Un lien peut être masqué par les autorisations de lecture. Les droits applicatifs ne sont pas déductibles du seul annuaire.

## Changer un mot de passe utilisateur

Ouvrez la fiche détaillée d’un utilisateur actif et vérifiez son compte et son chemin. Deux gestes sont disponibles selon le profil.

- **Changer le mot de passe** demande l’ancien mot de passe et deux saisies du nouveau. Une erreur sur l’ancien mot de passe peut contribuer au verrouillage du compte.
- **Réinitialiser le mot de passe** exige le droit délégué correspondant. Cette opération peut faire perdre l’accès à des données chiffrées. Le changement à la prochaine connexion est proposé par défaut. Si le mot de passe est défini sans expiration, cette option est refusée.

Confirmez la cible puis utilisez la fenêtre Windows. La validation doit intervenir sous deux minutes. **Annuler** ferme la saisie sans écriture ni reçu. Les valeurs sont masquées et restent hors de la WebView, du protocole JSON, de la CLI, du journal et du fichier maître. La console utilise une session LDAP signée et chiffrée et une seule [modification AD](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-adts/6e803168-f140-4d23-b2d3-c3a8ab5917d2). Un refus impose de contrôler la stratégie de domaine et la délégation. Aucune nouvelle tentative automatique.

Après acceptation, la console relit la date ou l’obligation de changement. Si la réinitialisation est vérifiée et le compte toujours verrouillé sur la fiche concordante, le déverrouillage est proposé avec une confirmation indépendante. Si celle-ci était déjà active, aucune nouvelle date ne permet de distinguer les deux états. Le reçu indique le résultat du contrôle. Une relecture ultérieure ne prouve pas quelle opération a eu lieu. La console n’essaie jamais de se connecter avec le mot de passe saisi.

Les modifications d’appartenance et de mot de passe exigent des comptes ordinaires actifs, un groupe principal standard et un [catalogue global accessible](https://learn.microsoft.com/en-us/windows/win32/adschema/a-tokengroups). Les protections identifiables, délégations Kerberos, SID historiques ou droits impossibles à contrôler bloquent la modification. Les postes doivent relever de l’unité de gestion. La modification du mot de passe exclut aussi les comptes de service identifiés. Les cinq interrupteurs sous **Configuration → Réglages et transferts → Fonctionnalités** ne confèrent aucun droit AD.

## Dépanner un compte

Recherchez le compte, ouvrez son nom puis sélectionnez **Lire la fiche et les groupes**. La fiche distingue l’activation du compte et son verrouillage. Une date de verrouillage s’affiche en UTC si le serveur la fournit et si le compte est encore verrouillé.

Sous **Délégations du compte d’annuaire actif**, la fiche indique si le contrôleur mentionne l’écriture de l’état du compte et, pour les utilisateurs, du verrouillage. La console consulte [allowedAttributesEffective](https://learn.microsoft.com/en-us/windows/win32/adschema/a-allowedattributeseffective) pour cet objet. Une indication favorable ne garantit pas la réussite de l’opération. Une réponse absente ou illisible laisse l’écriture inconnue. Ce diagnostic ne confère aucun droit et ne change pas les confirmations.

| État constaté sur la fiche | Action proposée |
| --- | --- |
| Utilisateur désactivé | **Réactiver le compte utilisateur** |
| Compte ordinateur désactivé dans l’unité de gestion | **Réactiver le compte ordinateur** |
| Utilisateur verrouillé, verrouillage daté | **Déverrouiller le compte utilisateur** |

Le déverrouillage d’un utilisateur et sa réactivation sont deux opérations distinctes. Si les deux sont nécessaires, vérifiez la fiche après la première. [Le contrôleur de domaine calcule le verrouillage](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-adts/b80798ae-1f8c-4d30-9d80-a1f3281e96e2). Une ancienne date seule ne suffit pas. Les comptes d’ordinateurs sont exclus de ce calcul. La réactivation d’un poste ne déverrouille pas une session Windows et ne répare pas une relation d’approbation rompue.

1. Vérifiez le profil **Annuaire** et les droits délégués sur l’unité. L’état doit provenir d’une fiche relue. Les groupes, contrôleurs et relations interdomaines ne sont pas des cibles.
2. Choisissez l’action puis contrôlez le compte et son chemin dans la confirmation. **Annuler** ferme la demande. La confirmation expire après deux minutes et ne vaut que pour cette fiche.
3. Vérifiez le résultat. Si une réponse manque, si le compte a changé ou si le serveur refuse, relisez la fiche avant de décider de la suite. WAPTEXT ne renouvelle jamais l’écriture automatiquement. Le relevé antérieur reste daté. **Actualiser** remet la liste à jour.

La console contrôle le GUID et le chemin, relit la valeur à modifier puis adresse une seule demande au [GUID de l’objet](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-adts/92a54869-38d7-4e71-a3be-5f67a0dcdd7e). Elle retire uniquement le [drapeau de désactivation](https://learn.microsoft.com/en-us/troubleshoot/windows-server/identity/useraccountcontrol-manipulate-account-properties) ou remet à zéro la date de verrouillage, sans modifier le mot de passe. Elle vérifie le résultat sur la même connexion avant de recharger la fiche. Une modification concurrente ou un délai de réplication peuvent exiger une nouvelle lecture. Une autre application peut déplacer l’objet pendant l’opération. Limitez les droits de modification de l’opérateur aux unités gérées.

Après confirmation, **Déploiement → Suivi** indique si le dépannage a été vérifié, s’il a échoué ou s’il reste à contrôler. Les lectures ne créent pas d’intervention. Une annulation s’inscrit seulement dans le [journal daté](SUIVI-REQUETES.md#journal-des-interventions). Le bilan de session de ces opérations ne contient ni l’identité du compte ni l’erreur brute. Il reste consultable après un changement de compte, une session perdue ou une reconnexion. Une déconnexion volontaire le vide.

## Reprendre une intervention

Dans **Relevés et interventions**, choisissez **Actualiser les reçus** puis **Vérifier la fiche**. Cette vérification recherche l’objet d’origine et compare son état actuel à l’état attendu. Elle n’envoie aucune nouvelle commande. Un état retrouvé ultérieurement ne prouve pas qui a réalisé l’opération.

Pour un **nom confirmé** avec un déplacement non confirmé, cliquez sur **Vérifier le déplacement restant**. Le moteur vérifie l’identité du poste, son nom actuel, son unité de départ et l’identité de l’unité de destination. Si tout correspond encore, **Rangement OU** présente uniquement le déplacement. Vérifiez les chemins puis confirmez séparément ou annulez. Une unité recréée, un poste différent ou un changement d’emplacement invalide la reprise. Ne relancez pas le renommage.

### Conservation locale

Les recherches mémorisées, les fiches conservées et les reçus sont protégés par Windows (DPAPI) dans le profil courant. La console les sépare par compte d’annuaire et périmètre. Ils restent hors du fichier maître et des exports portables. **Retirer → Confirmer le retrait** supprime une recherche ou une fiche locale. Les reçus d’intervention restent distincts.

La durée maximale est de 30 jours. La console écarte les entrées expirées à l’ouverture du journal. Un même profil Windows partage 100 entrées et 119 000 octets avant chiffrement. Les fiches et recherches occupent au plus 30 entrées et 85 000 octets. Les reçus vérifiés et les refus certains des opérations de groupe ou de mot de passe peuvent céder la place aux plus récents. Un résultat indéterminé reste protégé pendant cette période. Si le reçu préalable ne peut pas être enregistré, la commande est bloquée avant envoi. Contrôlez les reçus en attente et retirez les relevés devenus inutiles avec leur compte d’origine.

## Limites et contrôle

L’arbre pagine les descendants visibles par groupes de 40. Les favoris de l’arbre et les recherches non mémorisées restent en mémoire pendant la session. L’historique conserve jusqu’à 40 recherches avec un budget de 12 Mio pour les lignes, en gardant toujours la dernière recherche. Son effacement réinitialise également l’arbre et les favoris.

Le compte et le périmètre Windows déterminent les éléments visibles. Une branche vide ne prouve pas l’absence d’objets. Les liens WAPT sont recalculés à partir du parc chargé. La recherche et la consultation des groupes ne modifient aucun objet.

L’écriture de liens entre groupes, les requêtes LDAP arbitraires et le calcul exhaustif des droits effectifs restent hors périmètre. La mise en domaine est exclue. Consultez la [couverture détaillée de l’annuaire](COUVERTURE-ANNUAIRE.md).

Le test Rust `arbre_synthetique` génère `arbre-ad.json` à côté du fichier indiqué par `WX_FIXTURES`. Le parcours `Tests/test-arbre-ad.js` ouvre ces vues dans Chromium avec un pont simulé. Il vérifie le clavier, les branches imbriquées, les favoris, le chemin échappé, le filtre, les critères conservés, l’annulation de la confirmation et l’affichage d’un résultat incertain. Le parcours `Tests/test-recette-ad.js` va plus loin. Il relie la même page au contrôleur Rust de la console et à [un annuaire fictif](#rejouer-les-onze-contrôles-sur-un-annuaire-fictif). Une recette sur un annuaire de test autorisé reste nécessaire pour valider la délégation et les réponses LDAP réelles.

## Recette sur un domaine de test

Les essais automatisés utilisent des objets fictifs. Pour qualifier une délégation réelle, réserver une unité de recette, deux profils de test et des objets jetables. Garder les noms, chemins et journaux de cette recette hors du dépôt.

| Contrôle | Résultat attendu |
| --- | --- |
| Préparer un groupe de test, annuler puis le créer | Aucun objet après annulation. Après confirmation, un seul groupe vide, au bon emplacement et avec la portée choisie. |
| Ajouter un membre de test puis demander la suppression | La suppression reste bloquée. Vérifier également un groupe protégé et un groupe ayant un parent. |
| Retirer le membre, préparer la suppression puis modifier la description dans la même unité de recette | L’ancienne confirmation est refusée. Une nouvelle lecture est nécessaire. |
| Supprimer le groupe de test après contrôle des dépendances | La saisie inexacte reste bloquée. Le reçu et une recherche indépendante confirment l’absence de la seule cible. |
| Ouvrir la même fiche avec deux profils ayant des délégations différentes | Chaque lecture correspond au profil affiché. Les indications absentes restent inconnues. Aucun reçu de l’autre profil n’apparaît. |
| Comparer deux homonymes dans des branches différentes | Les chemins permettent de distinguer les groupes. Après fermeture, les relevés mémorisés restent comparables et datés. |
| Relire une recherche dont la première ligne a changé de page | Le GUID permet de retrouver la nouvelle page. Si la ligne est hors périmètre, la console revient au début et le signale. |
| Lire un verrouillage de test déjà journalisé, puis refaire la lecture avec un profil sans accès au journal | La date et le poste appelant correspondent au contrôleur interrogé. Le refus reste distinct d’une recherche sans résultat. |
| Annuler la réactivation d’un compte de test | L’état et le journal des interventions restent inchangés. Pour un essai d’écriture autorisé, vérifier séparément l’état après confirmation sur le même contrôleur, puis après réplication. |
| Reprendre un reçu partiel sur un poste de test | La préparation montre le seul déplacement. Annuler la confirmation et vérifier que le poste conserve son unité et son nouveau nom. Une unité recréée sous le même nom doit faire échouer la préparation. |
| Copier le ZIP et le fichier maître dans un autre profil Windows | Le profil de destination ne reçoit ni les relevés locaux ni les reçus de l’autre profil. |
| Exécuter un exemple LDAP dans une unité sans sous-unités puis sous la racine autorisée | Seuls les objets de la portée choisie sont visibles. Un attribut exclu ou une expression incomplète bloque la lecture. |
| Ajouter un premier membre de test puis retirer ce membre depuis l’autre fiche | Deux confirmations distinctes. Les deux reçus identifient le même groupe. La dernière vérification constate le retrait. |
| Tenter une modification sans délégation sur un groupe de recette | L’opération est refusée. Aucun autre membre n’a changé. |
| Annuler la fenêtre de saisie Windows | La fiche reste ouverte. Aucun envoi de modification et aucun reçu de mot de passe. |
| Changer puis réinitialiser un compte utilisateur jetable de recette | Vérifier les délégations avec l’administrateur du domaine, le refus par la stratégie, la date et l’obligation éventuelle de changement. Aucun secret dans les relevés. |

### Contrôles complémentaires de la 3.5-23

Ces onze contrôles sont à réaliser sur le banc isolé. Pour chacun, noter le profil de test, la version, le résultat de la lecture indépendante et le statut du reçu. Conserver les preuves dans l’espace privé de recette. Ne retirer les outils actuels qu’après avoir vérifié les usages indispensables.

| Parcours | Manipulation et résultat à contrôler |
| --- | --- |
| Index hors connexion | Comparer deux relevés compatibles avec une unité modifiée. Changer ensuite la structure de la branche. Le relevé incompatible déclenche un avertissement et ne produit aucun export présenté comme fusionné. |
| Sauvegardes | Choisir le délai minimal et rester dans une autre vue. Contrôler le passage à l’échéance et la conservation des copies protégées. Fermer puis rouvrir après une autre échéance pour vérifier le rattrapage. |
| Attributs | Utiliser une valeur fictive sur un utilisateur jetable. Vérifier la limite du schéma et le refus d’une extension indisponible. Modifier la fiche entre aperçu et envoi. Le changement concurrent doit rester intact. |
| Options de compte | Sur une fiche éligible, sélectionner les protections disponibles, comparer chaque effet, puis annuler. Vérifier l’absence de modification. Sur un compte jetable autorisé, vérifier que les autres indicateurs sont conservés. |
| Appartenances | Partir d’un utilisateur et revenir depuis son groupe principal. Vérifier séparément les membres directs et principaux, les unités hors périmètre et les résultats partiels. |
| Privilèges | Comparer un groupe connu et un homonyme de test. Vérifier que la console distingue l’identifiant du groupe, un indice de protection et un simple nom. Aucun de ces indices ne prouve à lui seul un droit effectif. |
| Création d’unité | Essayer un nom contenant une virgule. Relire le chemin et les propriétés, puis vérifier le refus si la protection demandée sur le parent est absente. |
| Déplacement | Choisir un groupe de test avec membres. Modifier son appartenance avant confirmation pour provoquer un refus. Reprendre sur une fiche fraîche puis vérifier GUID, membres et chemin de destination. |
| Retrait | Vérifier le refus d’une unité non vide, d’un compte actif et d’une confirmation expirée. Sur un seul objet jetable éligible et sauvegardé, vérifier séparément l’absence de la cible et la présence du parent et des objets voisins. |
| Droits | Filtrer et copier les prérequis d’une action. Relire la même fiche avec un profil délégué puis un profil restreint. Les indications inconnues doivent rester distinctes d’une autorisation. |
| Contrôleurs | Choisir deux sources du banc. Comparer les six services et les partenaires à un constat indépendant. Vérifier la restitution d’un refus et le rejet d’une sélection expirée. Aucun service ne doit changer d’état. |

### Rejouer les onze contrôles sur un annuaire fictif

Depuis la 3.5-24, les onze contrôles ci-dessus se rejouent sans domaine. La page livrée est pilotée au clic dans Chromium. Le contrôleur Rust de la console répond avec ses vrais contrôles, ses vraies confirmations et ses vraies relectures. Seuls l’annuaire et Windows sont remplacés, en mémoire, par [un domaine fictif](../Rust/src/directory/banc/domaine.rs) réservé aux tests. Aucun service réseau, aucun port et aucun fichier de la livraison ne sont ajoutés.

Depuis `Rust`, assemblez la page et jouez les contrats natifs. Depuis la racine, lancez ensuite les parcours. `CHROME` désigne le navigateur, `WX_SCENARIO` limite les parcours et `WX_SCREENS` reçoit les captures.

~~~bash
cargo run --locked --bin assembler -- --ecrire
cargo test --locked directory::banc::recette
cd .. && node Tests/test-recette-ad.js
WX_SCENARIO=index,options WX_SCREENS=captures node Tests/test-recette-ad.js
~~~

| Parcours | Gestes rejoués dans la page | Refus et pannes provoqués | À qualifier sur un vrai domaine |
| --- | --- | --- | --- |
| Index hors connexion `index` | Deux recensements par deux comptes, export, aperçu de fusion, relecture des écarts | Structure changée, relevé devenu incompatible, unité ignorée, coupure | Durée et limites sur une branche réelle, droits de lecture de chaque compte |
| Sauvegardes `sauvegardes` | Cadence d’une heure, copie manuelle, restauration, échéance dans une autre vue, réouverture | Protection conservée, question en attente, retard de cinq heures | Rotation des fichiers et écriture chiffrée du profil Windows. La rotation est jouée ici en mémoire. Le disque et le chiffrement relèvent des tests natifs de Windows. |
| Attributs `attributs` | Relecture ciblée, correction, relecture après écriture | Texte collé ou glissé trop long, borne du schéma, extension absente, valeur masquée, changement concurrent, réponse perdue | Schéma et délégations de l’annuaire visé |
| Options de compte `options` | Trois protections combinées, deux abandons, confirmation | Délégation retirée, révision dépassée, état final différent, réponse perdue, changement de fiche | Effet des protections sur les usages du compte |
| Appartenances `appartenances` | Du compte vers son groupe principal et retour, liens directs et imbriqués | Unité hors périmètre, liste masquée, ajout concurrent | Listes masquées par une délégation réelle |
| Privilèges `privileges` | Lecture des chemins et des trois indices | Homonyme sans identifiant reconnu, groupe protégé | Groupes et identifiants du domaine visé |
| Création d’unité `creation` | Nom avec virgule, adresse, ouverture depuis l’arbre | Protection du parent absente, homonyme créé entre-temps | Autorisations héritées par la nouvelle unité |
| Déplacement `deplacement` | Groupe avec membres, reprise sur une fiche fraîche | Membre ajouté après l’aperçu, groupe imbriqué, lecture retirée, nom déjà pris | Délégation sur les deux unités, réplication |
| Retrait `retrait` | Compte jetable désactivé, double saisie, relecture des voisins | Unité occupée ou dont un enfant est invisible, compte actif, confirmation expirée, lien ajouté ou masqué | Objets invisibles pour le compte actif, corbeille de l’annuaire |
| Droits `droits` | Filtre et copie des prérequis, même fiche avec deux profils | Profil restreint arrêté par l’état illisible du compte, champ sans délégation refusé par le contrôle natif | Vos profils et leurs délégations |
| Contrôleurs `controleurs` | Six services et partenaires de deux sources | Accès refusé, sélection expirée, source devenue injoignable affichée « Lecture indisponible · état inconnu » sans son ancien état | Accès réels aux services et à la réplication |

Le nom du parcours, en seconde position dans la première colonne, est aussi celui du fichier de tests natifs dans [Rust/src/directory/banc/recette](../Rust/src/directory/banc/recette). Chaque parcours relit les écritures reçues par l’annuaire fictif, hors de la console. Les pannes communes à plusieurs parcours, comme un refus, une réponse perdue ou une coupure, sont regroupées dans [pannes.rs](../Rust/src/directory/banc/recette/pannes.rs). Le refus d’un texte trop long, collé ou glissé, se rejoue dans la page et dans trois fenêtres avec `node Tests/test-collage.js`. Produisez d’abord ses vues fictives depuis `Rust` avec `WX_FIXTURES=../Tests/vues.json cargo test --locked --lib arbre_synthetique`. Une réussite prouve l’enchaînement et les refus sur ces données. Elle ne prouve ni les droits d’un compte réel ni la réponse d’un contrôleur de domaine.

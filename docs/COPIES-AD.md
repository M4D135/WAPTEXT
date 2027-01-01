# Copies et affectations de l’annuaire

Ouvrez **Explorateur AD → Espace local**. Les lectures, campagnes et déclarations sont privées et restent hors du fichier de configuration portable. Une copie locale ne permet aucune écriture dans l’annuaire.

## Comparer deux lectures

Dans **Écarts**, choisissez les copies de départ et d’arrivée parmi les trois versions conservées. Recherchez un GUID, un nom ou une ancienne valeur. Les résultats se parcourent par pages de 40. Une identité commune affiche les changements champ par champ. La réutilisation d’un compte, d’un DNS ou d’un chemin par un autre GUID déclenche une alerte distincte.

### Filtrer les écarts par responsable

Dans **Configuration → Réglages et transferts → Fonctionnalités**, activez **Garder les responsables dans les copies privées pour comparer les comptes**. Cette option est désactivée au départ. Elle exige les fonctions d’équipe et de copie de l’annuaire. Relisez ensuite les utilisateurs du périmètre et conservez une nouvelle copie.

Dans **Écarts**, choisissez le responsable. Son chemin distingue les homonymes. Une personne peut apparaître si elle dépendait de ce responsable dans la première ou la seconde copie. Le filtre sur l’unité et celui sur le responsable doivent correspondre du même côté. Les totaux continuent de décrire toute la comparaison.

**Responsable inconnu** peut signaler une copie antérieure à l’activation, un renseignement absent ou un accès limité. Un changement de responsable est signalé uniquement si les deux valeurs sont connues. Désactiver l’option coupe la collecte et masque les valeurs existantes. La purge de l’index retire les copies de l’espace actif et crée d’abord une sauvegarde de protection hors rotation automatique. Le recensement en cours et les sauvegardes locales peuvent donc encore contenir les responsables. Vérifiez le recensement séparément et consultez **Entretien → Sauvegardes locales** pour examiner les sauvegardes conservées.

Un absent peut résulter des filtres, des droits ou d’un déplacement. Contrôlez le périmètre et les avertissements puis relisez l’identité dans l’explorateur avant de conclure.

## Vérifier l’historique individuel

Dans **Explorateur AD**, ouvrez la fiche détaillée d’un utilisateur, d’un groupe ou d’un poste, puis choisissez **Historique local de la fiche**. Pour une unité d’organisation, fermez la fiche en cours, sélectionnez l’unité dans l’arbre et ouvrez **Historique local de l’unité**.

La consultation lit les copies, les collectes, les affectations et les constats d’assistance déjà conservés. Les champs communs sont comparés à la fiche affichée. La date d’une unité provient de sa propre lecture. Les textes libres des tickets et des procédures restent dans leurs dossiers. Pour les postes, le volet matériel apparaît si les collectes contiennent des données exploitables.

La liste rassemble jusqu’à 50 constats du même GUID. Elle signale à part jusqu’à 20 anomalies conservées et 10 alertes de session. Un autre GUID sur le même chemin, le même compte ou le même DNS reste distinct. Un GUID répété dans une copie exclut les fiches ambiguës de cette copie. L’affichage ne lance aucune lecture réseau ni sauvegarde et ne vaut pas journal exhaustif du domaine.

## Relire une unité

1. Dans l’explorateur, sélectionnez une unité. Dans **Hors connexion**, recensez sa branche puis classez le résultat. Les limites restent de 64 unités et 2 000 objets.
2. Sélectionnez de nouveau cette racine et ouvrez **Actualiser une unité de la copie**. Choisissez **Relire** pour une unité.
3. Vérifiez l’aperçu puis confirmez. Seuls les objets directs sont remplacés. Les autres unités conservent leurs dates. La copie précédente reste disponible.

Une réponse incomplète ou une identité incohérente laisse la copie intacte. Réessayez après vérification des accès. Si les sous-unités ont changé, recommencez le recensement. Les recherches simples et anciennes copies sans identifiants d’unités exigent un premier recensement. Cette opération volontaire ne synchronise pas plusieurs consoles.

## Reprendre les relectures

Dans **Hors connexion → Synchroniser la copie**, choisissez **Toutes les unités** ou **Partielles ou périmées**. La validité en heures se règle dans **Entretien**. La date de départ d’un recensement ne change pas. Chaque unité conserve sa propre date pour le calcul de la fraîcheur.

1. Vérifiez la liste des unités locales puis confirmez. La file appartient à cette version de la copie. Vous pouvez fermer la console.
2. Revenez sur cette copie et sélectionnez la racine d’origine dans l’explorateur ou dans les préférences de recensement. Cliquez sur **Relire la prochaine unité** ou choisissez la lecture groupée proposée dès que deux unités sont en attente.
3. Examinez les écarts puis confirmez. Un lot réunit jusqu’à huit unités dans une seule copie, avec un aperçu commun. Une réponse partielle, une interruption ou une annulation laisse tout le lot en attente. Les trois dernières versions restent disponibles sous le plafond de 4 Mio.
4. Si un objet a changé d’unité, relisez ensemble le départ et l’arrivée. Si un doublon subsiste ou si la structure a changé, arrêtez la file et recensez de nouveau la branche. **Arrêter la file** conserve les relevés déjà confirmés.

### Comparer deux consoles

Sur la première console, ouvrez un recensement complet puis **Synchroniser la copie → Préparer le fichier de contrôle**. Sur l’autre console, ouvrez un recensement complet de la même branche puis **Comparer un fichier**. La comparaison fonctionne hors connexion. Un changement de racine, d’identité ou de structure impose un nouveau recensement.

Le fichier privé contient le format, la version et des empreintes SHA-256 de la racine, des unités et de leurs objets directs. Il ne contient aucun nom, chemin, GUID ou attribut en clair. Les empreintes restent confidentielles. Gardez le fichier séparé du pack portable. Une concordance indique que les champs comparés sont identiques dans les deux copies. Elle ne garantit ni l’origine du fichier ni l’actualité des données.

Les différences proposent une file de relecture. Le fichier ne fournit ni cible de lecture, ni fiche à importer. Seules les unités déjà présentes sur la console destinataire peuvent être relues avec son compte. Les droits et les dates de lecture peuvent expliquer un écart persistant. Il n’y a aucune réplication automatique.

### Fusionner les relevés de plusieurs consoles

Ce second format échange la date, le nombre d’objets et les empreintes de chaque unité. Il permet de conserver la dernière observation entre plusieurs consoles, même hors connexion. Un constat partagé ne fournit aucune identité ni cible à l’annuaire. Protégez ces fichiers privés.

1. Ouvrez un recensement complet, sans file en cours. Dans **Synchroniser la copie → Fusionner les relevés de plusieurs consoles**, choisissez **Préparer le relevé fusionné**. Vérifiez le périmètre et choisissez un nouveau fichier JSON. L’export relit le fichier créé.
2. Sur une autre console, ouvrez un recensement complet de la même branche. Choisissez **Comparer un relevé** puis contrôlez les dates et les écarts. Une unité absente, doublée, étrangère ou datée de plus de deux minutes dans le futur interrompt la fusion.
3. Confirmez après vérification. La console contrôle à nouveau le fichier et la révision locale. La date la plus récente l’emporte par unité. À date égale, le constat local reste prioritaire. Les fiches et les dates de lecture de la copie restent intactes.
4. **Préparer la relecture des écarts** propose les seules unités dont les empreintes divergent du constat retenu. Seule une lecture avec votre compte actualise les fiches. Pour transmettre le résultat, préparez un nouveau relevé. Chaque export est volontaire et laisse les fichiers précédents intacts.

Si **Relevé précédent incompatible** apparaît, vérifiez l’horloge et la branche recensée. La rubrique s’ouvre d’elle-même dans ce cas pour que l’avertissement reste visible. Une unité recréée sous la même racine suffit à empêcher la comparaison. La console suspend le décompte des écarts et l’export fusionné. **Préparer le relevé local seul** crée un fichier à partir de vos propres lectures et conserve l’ancien relevé sur ce poste. Pour reprendre la fusion, choisissez **Comparer un relevé** avec un fichier compatible. Vérifiez le remplacement proposé avant de confirmer.

## Entretenir les sauvegardes

Dans **Entretien → Sauvegardes locales**, choisissez la sauvegarde périodique, un intervalle de 1 à 720 heures et une conservation de 1 à 30 sauvegardes. Vérifiez le réglage puis confirmez. Les réglages antérieurs restent calés sur les jours UTC jusqu’à leur modification.

La console ouverte vérifie les échéances du compte actif chaque minute entre deux opérations, même dans une autre vue. Après un échec, le prochain contrôle périodique attend quinze minutes. À la réouverture de l’espace ou avant un enregistrement, un contrôle permet de rattraper une échéance. Une sauvegarde manuelle ou de protection compte pour la période. Une date future suspend la création automatique. Vérifiez l’horloge du poste et actualisez la liste. Aucun service supplémentaire ne fonctionne quand la console est fermée.

La liste indique la révision, le nombre de copies et la taille de l’index en objets. La rotation automatique conserve les protections et les fichiers illisibles. L’option **Examiner les sauvegardes en excédent** liste les retraits manuels proposés, protections comprises. Vérifiez chaque ligne avant de confirmer. Une sauvegarde illisible est toujours conservée. Si l’espace ou la liste a changé, actualisez et revérifiez le choix.

Une purge ou une restauration nécessite une copie de protection avant le retrait ou le remplacement. La purge de l’index retire aussi le relevé fusionné. Une restauration remplace les données locales et les réglages de ce compte et de ce périmètre. La révision active avance pour empêcher une autre fenêtre de réécrire un ancien état.

## Retrouver un poste

Dans **Affectations**, indiquez un nom exact, compte ou GUID. **Chercher des postes** examine les déclarations, les observations disponibles, les anciennes affectations et les ordinateurs de la même unité directe. Un indice facultatif étend la recherche aux autres unités des copies. Précisez-le si plus de 40 pistes se présentent. Vérifiez chaque lien proposé avant confirmation.

Lors d’un import, **Décider poste par poste** permet de conserver la déclaration ou de choisir sa remplaçante pour chaque conflit. Vérifiez le récapitulatif avant de confirmer. **Retirer** prépare la suppression d’un lien local. L’historique permet de revenir à une version précédente.

### Échanger les affectations entre deux consoles

1. Dans **Affectations → Fusionner les affectations entre consoles**, choisissez **Préparer le fichier privé**. Vérifiez le nombre de liens puis enregistrez le fichier dans un dossier protégé.
2. Sur la console destinataire, conservez une copie des comptes et des postes. Ouvrez **Comparer un fichier JSON**. Chaque paire doit correspondre à un utilisateur et un poste déjà connus par GUID. Un nom identique ne suffit pas.
3. Examinez les liens proposés et décidez pour chaque conflit. Le choix initial conserve votre déclaration. Après confirmation, exportez la version retenue pour la transmettre en retour si nécessaire.

Ce fichier JSON non chiffré contient exclusivement le format, la version et les paires de GUID. Ces identifiants sont confidentiels. Ne joignez jamais ce fichier à une distribution publique. Les suppressions et les observations WAPT ne sont pas transférées. Un poste absent du fichier reste affecté sur la console destinataire. Une saisie accepte 100 lignes au plus. Un fichier et un profil acceptent 500 affectations.

## Reprendre une campagne

Depuis une recherche, préparez une collecte. Nommez-la pour la retrouver dans **Collecte**. Jusqu’à six campagnes peuvent coexister sous le plafond de 4 Mio de l’espace local. Changez de campagne pour reprendre son lot sans perdre les autres. Une septième campagne exige de libérer une place. La suppression présente un aperçu à confirmer.

Dans **Entretien**, choisissez **Assistance**, **Inventaire** ou **Liaison lente**. Le profil préremplit les valeurs et préserve les plages de collecte. **Valeurs enregistrées** annule les changements du formulaire. Pour conserver le nouveau profil, cliquez sur **Enregistrer le profil**.

Réglez la validité des utilisateurs, des ordinateurs et des groupes séparément. Laissez un champ vide pour suivre la valeur des campagnes. Dans **Entretien**, réglez la plage UTC, la taille du lot et la validité des relevés individuels de 5 minutes à 7 jours. Dans **Collecte**, relisez les résultats périmés puis reprenez les réponses incomplètes. Si une réponse partielle remplace une lecture réussie, la console conserve le dernier résultat valide et signale l’échec.

L’historique montre jusqu’à dix mesures par identité parmi les 500 mesures conservées. L’inventaire provient du parc WAPT déjà chargé. Les durées concernent les lectures et n’indiquent pas la cause certaine d’un ralentissement. Dans **Entretien**, comparez les durées par famille, les échecs et les réponses partielles. Ouvrez **Détailler par opération** pour isoler les reprises, les nouveaux relevés et les mesures périmées. Le seuil de lenteur est réglable en millisecondes. Les incidents récents indiquent les mesures à examiner en premier. La purge des mesures se gère séparément de la campagne.

## Vérifier la protection d’une nouvelle unité

Lors de la création, vous pouvez exiger que le parent refuse déjà explicitement à tout le monde la suppression d’enfants. Une lecture impossible ou un refus absent bloque alors la préparation ou la création. Après création, la console contrôle aussi les refus de suppression de l’unité et de son arborescence. Une alerte après création signifie que la protection reste à contrôler. Ne relancez pas la création.

La console ne modifie aucune permission. Ces contrôles conservateurs reconnaissent les refus directs simples décrits par [Microsoft](https://learn.microsoft.com/en-us/troubleshoot/windows-server/identity/retore-deleted-accounts-and-groups-in-ad). Ils ne calculent pas les droits effectifs.

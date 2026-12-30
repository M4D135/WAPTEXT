# Copies et affectations de l’annuaire

Ouvrez **Explorateur AD → Espace local**. Les lectures, campagnes et déclarations sont privées et restent hors du fichier de configuration portable. Une copie locale ne permet aucune écriture dans l’annuaire.

## Comparer deux lectures

Dans **Écarts**, choisissez les copies de départ et d’arrivée parmi les trois versions conservées. Recherchez un GUID, un nom ou une ancienne valeur. Les résultats se parcourent par pages de 40. Une identité commune affiche les changements champ par champ. La réutilisation d’un compte, d’un DNS ou d’un chemin par un autre GUID déclenche une alerte distincte.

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
2. Revenez sur cette copie et sélectionnez la racine d’origine dans l’explorateur ou dans les préférences de recensement. Cliquez sur **Relire la prochaine unité**.
3. Examinez les écarts puis confirmez. Une validation classe une nouvelle copie et avance la file d’une unité. Les trois dernières versions restent disponibles sous le plafond de 4 Mio. En cas de lecture partielle, d’interruption ou d’annulation, reprenez à la même unité.
4. Si la structure d’une branche change ou si un déplacement crée un doublon entre deux unités, arrêtez la file et recensez de nouveau la branche. **Arrêter la file** conserve les relevés déjà confirmés.

### Comparer deux consoles

Sur la première console, ouvrez un recensement complet puis **Synchroniser la copie → Préparer le fichier de contrôle**. Sur l’autre console, ouvrez un recensement complet de la même branche puis **Comparer un fichier**. La comparaison fonctionne hors connexion. Un changement de racine, d’identité ou de structure impose un nouveau recensement.

Le fichier privé contient le format, la version et des empreintes SHA-256 de la racine, des unités et de leurs objets directs. Il ne contient aucun nom, chemin, GUID ou attribut en clair. Les empreintes restent confidentielles. Gardez le fichier séparé du pack portable. Une concordance indique que les champs comparés sont identiques dans les deux copies. Elle ne garantit ni l’origine du fichier ni l’actualité des données.

Les différences proposent une file de relecture. Le fichier ne fournit ni cible de lecture, ni fiche à importer. Seules les unités déjà présentes sur la console destinataire peuvent être relues avec son compte. Les droits et les dates de lecture peuvent expliquer un écart persistant. Il n’y a aucune réplication automatique.

## Entretenir les sauvegardes

Dans **Entretien → Sauvegardes locales**, choisissez la sauvegarde périodique, un intervalle de 1 à 30 jours UTC et une conservation de 1 à 30 sauvegardes. Vérifiez le réglage puis confirmez. Les réglages antérieurs conservent une cadence quotidienne.

À échéance, la réouverture de l’espace local permet de rattraper une sauvegarde avant toute modification. La première écriture admissible déclenche aussi ce contrôle. Une copie manuelle ou de protection compte pour la période. Aucune tâche ne tourne quand la console est fermée.

La liste indique la révision, le nombre de copies et la taille de l’index en objets. Une sauvegarde illisible est signalée et conservée hors rotation. Après réduction du nombre à conserver, vous pouvez examiner les sauvegardes en excédent avant de confirmer leur retrait définitif. La rotation s’applique aussi au prochain archivage. Si l’espace ou la liste a changé, actualisez et revérifiez le choix.

Une restauration remplace les données locales et les réglages de ce compte et de ce périmètre. Vérifiez l’aperçu. Une copie de protection est créée avant le remplacement. La révision active avance pour empêcher une autre fenêtre de réécrire un ancien état.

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

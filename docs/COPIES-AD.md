# Copies et affectations de l’annuaire

Ouvrez **Explorateur AD → Espace local**. Les lectures, campagnes et déclarations sont privées et restent hors du fichier de configuration portable. Une copie locale ne permet aucune écriture dans l’annuaire.

## Comparer deux lectures

Dans **Écarts**, choisissez les copies de départ et d’arrivée parmi les trois versions conservées. Recherchez un GUID, un nom ou une ancienne valeur. Les résultats se parcourent par pages de 40. Une identité commune affiche les changements champ par champ. La réutilisation d’un compte, d’un DNS ou d’un chemin par un autre GUID déclenche une alerte distincte.

Un absent peut résulter des filtres, des droits ou d’un déplacement. Contrôlez le périmètre et les avertissements puis relisez l’identité dans l’explorateur avant de conclure.

## Relire une unité

1. Dans l’explorateur, sélectionnez une unité. Dans **Hors connexion**, recensez sa branche puis classez le résultat. Les limites restent de 64 unités et 2 000 objets.
2. Sélectionnez de nouveau cette racine et ouvrez **Actualiser une unité de la copie**. Choisissez **Relire** pour une unité.
3. Vérifiez l’aperçu puis confirmez. Seuls les objets directs sont remplacés. Les autres unités conservent leurs dates. La copie précédente reste disponible.

Une réponse incomplète ou une identité incohérente laisse la copie intacte. Réessayez après vérification des accès. Si les sous-unités ont changé, recommencez le recensement. Les recherches simples et anciennes copies sans identifiants d’unités exigent un premier recensement. Cette opération volontaire ne synchronise pas plusieurs consoles.

## Retrouver un poste

Dans **Affectations**, indiquez un nom exact, compte ou GUID. **Chercher des postes** examine les déclarations, les observations disponibles, les anciennes affectations et les ordinateurs de la même unité directe. Un indice facultatif étend la recherche aux autres unités des copies. Précisez-le si plus de 40 pistes se présentent. Vérifiez chaque lien proposé avant confirmation.

Lors d’un import, choisissez entre la conservation des déclarations locales et la proposition de remplacement. **Retirer** prépare la suppression d’un lien local. L’historique permet de revenir à une version précédente.

## Reprendre une campagne

Depuis une recherche, préparez une collecte. Dans **Entretien**, réglez la plage UTC, la taille du lot et la validité des relevés individuels de 5 minutes à 7 jours. Dans **Collecte**, relisez les résultats périmés puis reprenez les réponses incomplètes. Si une réponse partielle remplace une lecture réussie, la console conserve le dernier résultat valide et signale l’échec.

L’historique montre jusqu’à dix mesures par identité parmi les 500 mesures conservées. L’inventaire provient du parc WAPT déjà chargé. Les durées concernent les lectures et n’indiquent pas la cause certaine d’un ralentissement. La purge des mesures se gère séparément de la campagne.

## Vérifier la protection d’une nouvelle unité

Lors de la création, vous pouvez exiger que le parent refuse déjà explicitement à tout le monde la suppression d’enfants. Une lecture impossible ou un refus absent bloque alors la préparation ou la création. Après création, la console contrôle aussi les refus de suppression de l’unité et de son arborescence. Une alerte après création signifie que la protection reste à contrôler. Ne relancez pas la création.

La console ne modifie aucune permission. Ces contrôles conservateurs reconnaissent les refus directs simples décrits par [Microsoft](https://learn.microsoft.com/en-us/troubleshoot/windows-server/identity/retore-deleted-accounts-and-groups-in-ad). Ils ne calculent pas les droits effectifs.

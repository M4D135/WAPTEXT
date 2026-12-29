# Sites et carte

**Parc → Sites et carte** s’ouvre sur la liste des sites, classés par nombre de postes avec signal puis par effectif. La liste fonctionne aussi sans référentiel géographique. Le panneau du site actif présente ses motifs d’intervention, ses principaux services et ses actions.

## Trouver les postes à examiner

1. Recherchez un code de site, une commune, un service ou un poste. Choisissez un motif, cochez éventuellement **Sélection** pour limiter la recherche aux fiches déjà cochées, puis cliquez sur **Appliquer**.
2. Un code métier connu privilégie le rattachement exact, sans distinction de casse. Un nom de poste, un service, un libellé de lieu ou une unité d’annuaire contenant les mêmes lettres ne ramène aucun autre site. Cette règle s’applique aussi si le filtre élimine tous les postes du site. Pour les autres recherches, le texte peut correspondre à une partie du nom.
3. Cliquez sur un nom pour afficher son détail. Dans la ligne, le nombre de **Postes** ouvre le périmètre filtré du site et le nombre **Avec signal** limite cette consultation aux fiches concernées. Le bouton **Lot** transmet les mêmes fiches que **Postes** à la préparation d’un lot. Ces commandes sont également accessibles depuis le panneau actif. Aucune action distante ne part depuis cette page.

La vue **Postes** ouvre un périmètre de consultation. La préparation d’un lot, elle, sélectionne explicitement les fiches du site. Après une actualisation du parc, rouvrez la liste des sites avant de reprendre une sélection. Le contrôleur vérifie la révision du relevé et recalcule les indices sur les fiches disponibles.

## Afficher la carte

Si le filtre contient des lieux géolocalisés, **Carte** et **Liste des sites** basculent entre les deux présentations sans changer le filtre, le site actif ou la sélection. Un repère correspond au site de rattachement des fiches du relevé WAPT. Ses coordonnées proviennent du référentiel des lieux. Elles ne donnent pas la position physique d’un poste ou d’une personne.

Survolez un repère ou donnez-lui le focus pour lire son libellé et ses effectifs. Activez un groupe pour rapprocher la vue. Cliquez sur un repère individuel pour ouvrir son panneau. Les deux lignes de chaque repère conservent le code du site ou la taille du groupe à côté de la valeur demandée.

| Couche | Repère unique | Groupe bleu |
| --- | --- | --- |
| Sites | Code abrégé et effectif filtré | Nombre de lieux précédé de × et effectif total filtré |
| Postes | Effectif filtré puis code | Effectif total filtré puis nombre de lieux |
| Avec signal | Postes à examiner puis code | Postes à examiner puis nombre de lieux |

Un repère individuel rose signale une erreur WAPT ou d’audit. L’ocre indique un autre signal, par exemple une mise à jour, une indisponibilité ou un rattachement à vérifier. Le vert indique qu’aucun de ces signaux n’apparaît dans le relevé. Le gris correspond à un lieu sans poste dans la vue. Un poste qui cumule plusieurs motifs compte une seule fois dans **Avec signal**. Les colonnes par motif peuvent donc totaliser davantage que le nombre de fiches.

## Naviguer

- **Agrandir la carte** donne toute la largeur disponible au fond et place le panneau du site en dessous. **Échap** revient à la présentation initiale.
- Utilisez **+** et **−** pour parcourir les trois niveaux de rapprochement. Le zoom se centre sur le site actif géolocalisé ou sur le premier site disponible dans le classement. **Vue d’ensemble** retrouve l’emprise initiale du filtre.
- Après un zoom, faites glisser le fond ou utilisez les flèches lorsque la carte a le focus. Au clavier, **Tabulation** parcourt les repères, **Entrée** ou **Espace** les active. Les touches **+**, **−** et **Début** pilotent aussi le cadrage.
- L’échelle indique une distance approximative au centre de la projection. Le bandeau inférieur affiche le nombre de sites visibles sur le total géolocalisé, puis la latitude et la longitude du centre. Le panneau affiche séparément les coordonnées du site actif.

Les lieux proches sont regroupés aux petites échelles. Au dernier niveau, un trait relie un repère décalé à son point réel pour distinguer les lieux superposés. Le tableau reste utilisable quelle que soit la densité.

## Lieux manquants et confidentialité

**Configurer les lieux** permet de vérifier les coordonnées et les associations. Un code absent ou invalide reste dans **À identifier**. Un lieu sans code associé ne reçoit aucun poste automatiquement. **Voir les postes hors carte** ouvre les fiches filtrées dépourvues de coordonnées valides. Si aucun site n’est géolocalisé, le tableau reste accessible et le panneau propose une répartition par effectifs.

La projection, les libellés, les fonds et les gestes fonctionnent localement, sans demande de tuiles ni géocodage externe. Les fichiers cartographiques livrés ne contiennent que des limites et noms administratifs publics. Gardez les référentiels privés, exports et captures d’un parc réel hors du dépôt.

Pour compléter une fiche, consultez [Gérer la liste et les coordonnées](CONFIGURATION.md#gérer-la-liste-et-les-coordonnées). La recherche facultative ouvre Google Maps dans le navigateur avec le texte public que vous saisissez. La carte intégrée ne déclenche aucune recherche. Après confirmation, un code rattaché utilise les coordonnées du site de destination sur le relevé courant.

## Étendue et crédits

- Le fond départemental couvre la France métropolitaine, Corse comprise. Le fond détaillé présente les limites communales des Bouches-du-Rhône lorsque les sites se concentrent dans cette région. Les noms administratifs servent de repères visuels. Ils ne déterminent aucune affectation WAPT.
- En dehors de la couverture, les coordonnées restent disponibles sur une grille géographique. Le cadrage rapproche les sites situés de part et d’autre du méridien de 180°. La projection équirectangulaire locale est indicative, particulièrement aux hautes latitudes.
- Sources de 2018, IGN ADMIN EXPRESS COG pour les tracés, INSEE pour les noms et codes, conversion [France GeoJSON de Grégoire David](https://github.com/gregoiredavid/france-geojson), [Licence Ouverte 2.0](https://www.data.gouv.fr/pages/legal/licences/etalab-2-0).
- Données utilisées pour les [départements](https://github.com/gregoiredavid/france-geojson/blob/master/departements-version-simplifiee.geojson), le [contour détaillé du département](https://github.com/gregoiredavid/france-geojson/blob/master/departements/13-bouches-du-rhone/departement-13-bouches-du-rhone.geojson) et les [communes](https://github.com/gregoiredavid/france-geojson/blob/master/departements/13-bouches-du-rhone/communes-13-bouches-du-rhone.geojson). WAPTEXT simplifie les limites, place des libellés à l’intérieur des surfaces et masque ceux qui recouvriraient les repères. Les limites historiques simplifiées ne constituent pas une référence cadastrale.

## Vérification hors ligne

Les tests de `Rust/src/studio/terrain/tests.rs` couvrent notamment les groupes denses, le changement de couche, les déplacements, les sites sans coordonnées, les sites hors couverture, l’antiméridien et l’identité des périmètres. `Tests/test-terrain.js` rejoue les vues synthétiques produites par `studio::tests::ecrans_synthetiques`. Le jeu d’essai comprend 2 844 fiches et 26 lieux. Le site VA doit ouvrir 218 fiches dont 90 avec signal et préparer un lot de 218 postes. Un résultat d’une autre révision doit être refusé.

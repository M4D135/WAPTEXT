# Sites et carte

**Parc → Sites et carte** s’ouvre sur la liste des sites, classés par nombre de postes avec signal puis par effectif. La liste fonctionne aussi sans référentiel géographique. Le panneau du site actif présente ses motifs d’intervention, ses principaux services et ses actions.

## Trouver les postes à examiner

1. Recherchez un code de site, une commune, un service ou un poste. Choisissez un motif, cochez éventuellement **Sélection** pour limiter la recherche aux fiches déjà cochées, puis cliquez sur **Appliquer**.
2. Un code métier connu privilégie le rattachement exact, sans distinction de casse. Un nom de poste, un service, un libellé de lieu ou une unité d’annuaire contenant les mêmes lettres ne ramène aucun autre site. Cette règle s’applique aussi si le filtre élimine tous les postes du site. Pour les autres recherches, le texte peut correspondre à une partie du nom.
3. Cliquez sur un nom pour afficher son détail. Dans la ligne, le nombre de **Postes** ouvre le périmètre filtré du site et le nombre **Avec signal** limite cette consultation aux fiches concernées. Le bouton **Lot** transmet les mêmes fiches que **Postes** à la préparation d’un lot. Ces commandes sont également accessibles depuis le panneau actif. Aucune action distante ne part depuis cette page.

La vue **Postes** ouvre un périmètre de consultation. La préparation d’un lot, elle, sélectionne explicitement les fiches du site. Après une actualisation du parc, rouvrez la liste des sites avant de reprendre une sélection. Le contrôleur vérifie la révision du relevé et recalcule les indices sur les fiches disponibles.

**Cause dominante** indique un motif commun à au moins deux postes et à un tiers des fiches à traiter sur le site. Demandez le **Relevé étendu** pour examiner les paquets en erreur. Cliquez sur le motif ou un service pour consulter ses postes. **Lot signal seul** remplace la sélection par les postes du site avec signal. **Lot sur ces sites…** affiche les effectifs par site avant **Préparer ce lot**.

## Afficher la carte

**Carte** et **Liste des sites** basculent entre les deux présentations sans changer le filtre, le site actif ou la sélection. Un repère correspond au site de rattachement des fiches du relevé WAPT. Ses coordonnées proviennent du référentiel des lieux. Elles ne donnent pas la position physique d’un poste ou d’une personne.

Sur un écran très large, la liste, la carte et la fiche du site actif tiennent côte à côte dès que la vue dispose de 2 150 pixels CSS. **Agrandir la carte** masque la liste et place la fiche en dessous. Sur un écran plus petit, les deux boutons alternent entre la liste et la carte.

Survolez un repère ou donnez-lui le focus pour lire son libellé et ses effectifs. Activez un groupe pour rapprocher la vue. Cliquez sur un repère individuel pour ouvrir son panneau. Les deux lignes de chaque repère conservent le code du site ou la taille du groupe à côté de la valeur demandée.

| Couche | Repère unique | Groupe bleu |
| --- | --- | --- |
| Sites | Code abrégé et effectif filtré | Nombre de lieux précédé de × et effectif total filtré |
| Postes | Effectif filtré puis code | Effectif total filtré puis nombre de lieux |
| Avec signal | Postes à examiner puis code | Postes à examiner puis nombre de lieux |

Depuis [Supervision → Sites](SUIVRE-ET-PRESENTER.md#repérer-les-sites-à-examiner), **Voir sur la carte** ouvre la couche **Dégradation**. Elle compare les erreurs à celles du relevé précédent. Une variation d’effectif supérieure à 20 % rend la comparaison impossible.

Un repère individuel rose signale une erreur WAPT ou d’audit. L’ocre indique un autre signal, par exemple une mise à jour, une indisponibilité ou un rattachement à vérifier. Le vert indique qu’aucun de ces signaux n’apparaît dans le relevé. Le gris correspond à un lieu sans poste dans la vue. Un poste qui cumule plusieurs motifs compte une seule fois dans **Avec signal**. Les colonnes par motif peuvent donc totaliser davantage que le nombre de fiches.

## Choisir un fond

- **Hors ligne** affiche les contours intégrés au portable. Ce choix est actif à l’ouverture.
- **Plan IGN** affiche un plan détaillé. **Photo aérienne** affiche les orthophotographies disponibles pour la zone. La date de prise de vue varie selon le lieu.
- Confirmez la première demande en ligne. L’IGN reçoit votre adresse IP, le type de fond, la taille d’image et une emprise géographique arrondie vers l’extérieur. Un zoom précis peut permettre de déduire le quartier consulté. Si la zone est confidentielle, gardez **Hors ligne**.
- Un changement de cadrage peut demander une nouvelle image. Les repères, les libellés, les effectifs et les fiches restent locaux. Un retour à **Hors ligne**, à **Liste des sites** ou à une autre page arrête les demandes. Le prochain passage en ligne requiert un nouvel accord.
- Pour interdire les deux fonds en ligne, décochez **Plan IGN et photos aériennes en ligne** dans **Configuration → Réglages et transferts → Fonctionnalités → Parc**.

Le contrôleur utilise le [service WMS Raster de la Géoplateforme](https://cartes.gouv.fr/aide/fr/guides-utilisateur/utiliser-les-services-de-la-geoplateforme/diffusion/wms-raster/) de l’IGN. Il calcule la zone depuis le cadre de la vue, sans accepter d’URL de la page. Les deux couches sont `GEOGRAPHICALGRIDSYSTEMS.PLANIGNV2` et `ORTHOIMAGERY.ORTHOPHOTOS`. L’appel HTTPS direct à `data.geopf.fr` ne réutilise ni session WAPT, ni certificat client, ni identifiants. Le dernier fond demandé peut être réutilisé en mémoire. Aucun cache de photos n’est écrit dans le dossier portable.

En cas d’erreur réseau, de réponse invalide ou de cadrage incompatible, WAPTEXT indique que le fond IGN est indisponible et conserve les repères locaux. Vérifiez l’heure de la demande puis cliquez sur **Réessayer** si nécessaire. La couverture dépend de la couche, du territoire et du niveau de zoom. Le fournisseur peut renvoyer une image partiellement ou entièrement vide. Le mode en ligne nécessite un accès HTTPS direct.

## Naviguer

- **Agrandir la carte** donne toute la largeur disponible au fond et place le panneau du site en dessous. **Échap** revient à la présentation initiale.
- Utilisez **+** et **−** pour parcourir les trois niveaux de rapprochement. Le zoom se centre sur le site actif géolocalisé ou sur le premier site disponible dans le classement. **Vue d’ensemble** retrouve l’emprise initiale du filtre.
- Après un zoom, faites glisser le fond ou utilisez les flèches lorsque la carte a le focus. Au clavier, **Tabulation** parcourt les repères, **Entrée** ou **Espace** les active. Les touches **+**, **−** et **Début** pilotent aussi le cadrage.
- Sur un repère, les flèches passent au voisin et **Entrée** ouvre le lieu ou le groupe. **Vue précédente** retrouve jusqu’à vingt cadrages antérieurs. Changer de filtre efface cet historique.
- L’échelle indique une distance approximative au centre de la projection. Le bandeau inférieur affiche le nombre de sites visibles sur le total géolocalisé, puis la latitude et la longitude du centre. Le panneau affiche séparément les coordonnées du site actif.

Les lieux proches sont regroupés aux petites échelles. Au dernier niveau, un trait relie un repère décalé à son point réel pour distinguer les lieux superposés. Le tableau reste utilisable quelle que soit la densité.

## Lieux manquants et confidentialité

**Configurer les lieux** permet de vérifier les coordonnées et les associations. Un code absent ou invalide reste dans **À identifier**. Un lieu sans code associé ne reçoit aucun poste automatiquement. **Voir les postes hors carte** ouvre les fiches filtrées dépourvues de coordonnées valides. Si aucun site n’est géolocalisé, le tableau reste accessible et le panneau propose une répartition par effectifs.

Si le compteur affiche zéro site géolocalisé, **Carte** reste accessible. Si le filtre exclut tous les lieux, **Afficher tous les lieux** rétablit le périmètre. Si aucun lieu n’est chargé, ouvrez **Sites et lieux** et confirmez l’import après vérification de l’aperçu. Si les fiches sont présentes sans coordonnées, complétez leur latitude et leur longitude. Après une mise à jour dans un nouveau dossier, fermez la console et vérifiez la présence de votre fichier privé `WAPTEXT-Master.json` à côté de `WAPTEXT.exe`. Préservez toute version existante avant de la remplacer.

En mode **Hors ligne**, la projection, les libellés, le fond et les gestes fonctionnent localement, sans demande de tuiles ni géocodage externe. Les fichiers cartographiques livrés ne contiennent que des limites et noms administratifs publics. Gardez les référentiels privés, exports et captures d’un parc réel hors du dépôt.

Pour compléter une fiche, consultez [Gérer la liste et les coordonnées](CONFIGURATION.md#gérer-la-liste-et-les-coordonnées). La recherche facultative ouvre Google Maps dans le navigateur avec le texte public que vous saisissez. La carte intégrée ne déclenche aucune recherche. Après confirmation, un code rattaché utilise les coordonnées du site de destination sur le relevé courant.

## Étendue et crédits

- Le fond départemental couvre la France métropolitaine, Corse comprise. Le fond détaillé présente les limites communales des Bouches-du-Rhône lorsque les sites se concentrent dans cette région. Les noms administratifs servent de repères visuels. Ils ne déterminent aucune affectation WAPT.
- En dehors de la couverture, les coordonnées restent disponibles sur une grille géographique. Le cadrage rapproche les sites situés de part et d’autre du méridien de 180°. La projection équirectangulaire locale est indicative, particulièrement aux hautes latitudes.
- Sources de 2018, IGN ADMIN EXPRESS COG pour les tracés, INSEE pour les noms et codes, conversion [France GeoJSON de Grégoire David](https://github.com/gregoiredavid/france-geojson), [Licence Ouverte 2.0](https://www.data.gouv.fr/pages/legal/licences/etalab-2-0).
- Données utilisées pour les [départements](https://github.com/gregoiredavid/france-geojson/blob/master/departements-version-simplifiee.geojson), le [contour détaillé du département](https://github.com/gregoiredavid/france-geojson/blob/master/departements/13-bouches-du-rhone/departement-13-bouches-du-rhone.geojson) et les [communes](https://github.com/gregoiredavid/france-geojson/blob/master/departements/13-bouches-du-rhone/communes-13-bouches-du-rhone.geojson). WAPTEXT simplifie les limites, place des libellés à l’intérieur des surfaces et masque ceux qui recouvriraient les repères. Les limites historiques simplifiées ne constituent pas une référence cadastrale.

## Vérification hors ligne

Les tests de `Rust/src/studio/terrain/tests.rs` couvrent notamment les groupes denses, le changement de couche, les déplacements, les sites sans coordonnées, les sites hors couverture, l’antiméridien et l’identité des périmètres. `Tests/test-terrain.js` rejoue les vues synthétiques produites par `studio::tests::ecrans_synthetiques`. Le jeu d’essai comprend 2 844 fiches et 26 lieux. Le site VA doit ouvrir 218 fiches dont 90 avec signal et préparer un lot de 218 postes. Un résultat d’une autre révision doit être refusé.


## Contrôle en ligne facultatif

Sur un banc autorisé, utilisez des lieux fictifs près d’une zone publique couverte. Annulez la première demande puis vérifiez que le fond local reste sélectionné. Choisissez **Photo aérienne**, confirmez, passez à **Plan IGN**, déplacez la carte après un zoom et contrôlez que les repères restent alignés. Comparez les effectifs des repères aux lignes du tableau et vérifiez que la sélection reste inchangée. Quittez la page et rouvrez-la pour contrôler le retour hors ligne.

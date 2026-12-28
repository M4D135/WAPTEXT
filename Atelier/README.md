# WAPTEXT Config 1.1.2

L’atelier réunit dans un seul fichier la carte des sites, les codes de renommage, la préproduction et le thème de WAPTEXT. Il fonctionne localement, sans connexion au serveur WAPT ni à l’annuaire. Extrayez le ZIP complet et ouvrez `WAPTEXT-Config.exe`. Le moteur WebView2 doit être installé et `WebView2Loader.dll` doit rester à côté de l’exécutable.

**Les exports JSON et ZIP sont privés et non chiffrés.** Choisissez un dossier local protégé, hors synchronisation. Ne publiez ni les sources ni les fichiers exportés. Vérifiez aussi les libellés et les alias saisis librement.

## Premier essai avec les trois exemples fournis

1. Cliquez sur **Dossier**, choisissez `Exemples` et cochez les trois fichiers. Le bouton **Fichiers** permet aussi de les sélectionner ensemble.
2. Cliquez sur **Analyser la sélection**. Vérifiez les deux lieux proposés et le thème sombre. L’alias Campus rattache le code ZA au lieu Atelier / Est. Le filtre **Préproduction** isole ce lieu, avec le service de préproduction 004 et le code de service 015 au catalogue. Décochez le filtre pour revoir les deux lieux.
3. Dépliez **Sources reconnues**. Pour chaque lieu, le détail sous le nom indique la provenance et le résultat de la fusion.
4. Attribuez aussi ZA à Atelier Ouest et relancez l’analyse. Le doublon bloque l’export. Remplacez ce second code par BB et recommencez.
5. Cliquez sur **Créer WAPTEXT-Master.json** et choisissez un dossier Windows local. Le nom du fichier est imposé. L’atelier crée uniquement le fichier JSON.
6. Si vous souhaitez aussi conserver les choix et les fichiers à importer séparément, cliquez sur **Exporter le ZIP** et choisissez un nom libre. Le master de l’archive est identique au fichier JSON direct pour un même aperçu.

Avant chaque export, l’atelier relit les fichiers cochés et compare le résultat et les choix à l’aperçu. Si la lecture échoue ou si le contenu à exporter a changé, relancez l’analyse. L’atelier refuse les liens, les jonctions et le remplacement d’un fichier existant. Une annulation permet de choisir une autre destination.

## Utiliser le fichier unique avec WAPTEXT 3.5-3

1. Fermez la console. Choisissez un dossier local protégé contenant `WAPTEXT.exe`. Si vous n’y avez pas accès en écriture, préparez le fichier dans un autre dossier local et demandez à un administrateur de le déposer.
2. Placez `WAPTEXT-Master.json` à côté de `WAPTEXT.exe`. Pour une mise à jour, sauvegardez et déplacez l’ancien fichier avant d’installer le nouveau. Ne distribuez pas vos fichiers sources ni le fichier de choix.
3. Rouvrez la console et contrôlez les sites et les codes de préproduction. Les sites et le thème fournis près du programme sont prioritaires. Réexportez les changements de ces rubriques avant de fermer la console. Pour revenir en arrière, fermez la console et rétablissez l’ancien fichier ou retirez le nouveau.

Un administrateur peut aussi distribuer un fichier commun sous `%ProgramData%\WAPTEXT`. Réservez l’écriture aux administrateurs et donnez la lecture aux utilisateurs concernés. Les préférences du profil priment sur ce fichier commun en l’absence de configuration portable. L’atelier ne modifie ni les droits ni l’annuaire et ne renomme aucun poste.

## Fichiers acceptés

| Source | Données retenues |
| --- | --- |
| Sites et communes | CSV à points-virgules avec les colonnes `Type`, `Id`, `VilleId`, `Nom`, `Alias`, `Latitude`, `Longitude`. Les lignes Site sont reliées aux lignes Ville par leur identifiant. Séparez les alias par une barre verticale. Les deux coordonnées peuvent rester vides. Les adresses et contacts sont ignorés. |
| Sites et unités d’organisation | JSON avec `OUSite` (`Nom`, `OU`) ou `V2DirectorySites` (`Name`, `Code`, `OU`). L’atelier rapproche les entrées portant le même chemin. Il garde le nom de la première unité comme alias et écarte le reste du chemin. Il reconnaît les virgules échappées par `\,` ou `\2C`. Les entrées `TAGS` attribuent un code par correspondance littérale de `Site` et `Tag`. |
| Renommage et préproduction | Les codes de `NameCatalogue` sont reliés au site par `Site` et `Service`. Les sections `OUBase` et `CONF` indiquent le site et le service de préproduction. |
| Codes de sites | Export natif du référentiel de codes, schéma 1, avec `kind`, `version`, `sites` et `services`. Chaque entrée de `sites` associe un nom littéral `pattern` à un `code`. Les jokers et doublons font refuser le fichier entier. Le tableau `services` peut être vide. Seuls les codes de services reliés à un site sont repris. Les noms de services ne sont pas exportés. |
| Préférences d’affichage | Export de préférences v1. Seul le thème `light`, `dark` ou `system` est repris. Les comptes, autres préférences et widgets restent exclus. |
| WAPTEXT | Référentiels `WAPTEXT-Sites-1` et configurations `WAPTEXT-Master-1`. Les fichiers d’affichage se chargent séparément dans la console. |

Utilisez les exports d’origine, sans modifier les identifiants de format. Les sources peuvent porter les extensions JSON, TXT ou CSV, en UTF-8 ou en UTF-16 LE avec marqueur. L’atelier accepte jusqu’à 32 fichiers cochés, 2 Mio par fichier et 6 Mio au total. Le résultat est limité à 250 lieux et 48 alias par lieu. Le fichier des sites doit occuper moins de 510 Kio. Le master ne peut pas dépasser 1 Mio.

## Contrôler la préproduction

- L’entrée `OUBase` dont le champ `Nom` vaut `PREPROD` désigne la préproduction. Le rapprochement avec une fiche d’annuaire utilise le chemin d’OU complet. Seuls les champs de nommage et les alias utiles sont exportés.
- `CONF[].PreprodSite` est le **code de service** de préproduction, distinct du code du site. Les zéros initiaux sont conservés. Une préproduction isolée reçoit sa propre fiche, sans position ou code de site inventé.
- Cochez **Préproduction** pour vérifier la fiche. Le champ de recherche retrouve aussi un code de service. Dépliez **Codes de services** pour relire les codes du catalogue. Un service de préproduction peut exister indépendamment de ce catalogue.
- Les champs facultatifs de chaque lieu sont `preprod` (booléen), `siteType` (`site` ou `preprod`), `preprodService` et `services`. Chaque code de service contient de 1 à 6 lettres latines non accentuées ou chiffres. Un lieu accepte 256 codes de services distincts. Un seul lieu de préproduction est autorisé après fusion.
- En mode **Compléter**, l’atelier réunit les listes de services et écarte les doublons. Des codes de préproduction contradictoires bloquent l’export. Vérifiez l’ordre des sources et corrigez le conflit avant de confirmer vos choix.

## Résoudre un écart et reprendre le travail

- **Associer les sites** relie un nom de l’annuaire ou du référentiel de codes à un lieu du CSV. Pour les noms et alias identiques, la correspondance est automatique et ignore la casse. Une ambiguïté réclame une décision.
- **Sites en commun** permet de compléter les champs vides, garder la fiche existante ou remplacer ses valeurs par celles de la source suivante. Plusieurs thèmes détectés demandent un choix explicite.
- Chaque **code du site** contient de 1 à 8 lettres latines non accentuées ou chiffres. Un tiret exclut le lieu de la détection. Effacez le champ pour reprendre la valeur d’origine, puis relancez l’analyse.
- **Annuler un choix** permet de revenir sur les 24 dernières modifications des options, associations et codes. Changer les fichiers cochés conserve ces choix. Utilisez **Tout effacer** avant de changer d’organisation.

## Contenu du ZIP et utilisation dans WAPTEXT

| Fichier | Utilisation |
| --- | --- |
| `WAPTEXT-Master.json` | Rouvrez ce fichier dans l’atelier pour repartir des valeurs fusionnées. Il contient les sites, leurs règles de nommage et le thème éventuel. |
| `WAPTEXT-Choix.json` | Gardez ce fichier dans l’espace de préparation. Sélectionnez les nouvelles sources puis utilisez **Reprendre les choix**. Corrigez les associations et codes devenus obsolètes avant de réexporter. |
| `WAPTEXT-Sites.json` | Présent si des sites ont été retenus. Dans **Configuration → Sites et lieux**, exportez le référentiel existant avant tout remplacement intégral. Importez le fichier, contrôlez l’aperçu et confirmez. |
| `WAPTEXT-Affichage.json` | Présent si un thème a été retenu. Dans **Configuration → Réglages et transferts**, sélectionnez **Affichage**. L’import applique le thème et remet le volet initial sur « aucun ». |
| `LISEZ-MOI.txt` | Mode d’emploi à conserver avec l’archive. |

Le format `WAPTEXT-Choix-1` conserve uniquement `format`, `policy` (complete, keep ou replace), `theme` (auto, light, dark ou system), `links` (nom du site vers lieu du CSV) et `codes` (libellé vers code ou tiret). L’atelier refuse les champs inconnus ou dupliqués dans ce fichier. Les documents originaux et leurs chemins ne sont pas inclus dans le ZIP.

## Vérification en développement

Conservez l’arborescence du dépôt, car l’atelier et la console partagent le lecteur des règles de nommage dans `Rust/src/studio/locations`. Depuis le dossier `Atelier`, lancez `cargo test --locked` puis `cargo build --release --locked`. Pour tester l’interface hors Windows, construisez aussi le harnais avec `cargo build --locked`, puis exécutez `node test-interface.js` avec les dépendances de test installées. Les variables `WX_CONFIG_TEST_BIN` et `CHROME` permettent de spécifier les chemins du harnais et du navigateur. Le parcours vérifie notamment les conflits de codes, la reprise des choix, le refus d’un fichier modifié, les règles de préproduction, l’annulation et les deux formats d’export. Les tests Rust comparent les octets du master dans les deux exports et vérifient le refus d’écrasement. Les dialogues natifs relèvent de la recette Windows.

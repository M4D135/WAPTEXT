# WAPTEXT Config 1.1.1

L’atelier prépare les sites, leurs correspondances et le thème de WAPTEXT. Il fonctionne localement, sans connexion au serveur WAPT ni à l’annuaire. Extrayez le ZIP complet et ouvrez `WAPTEXT-Config.exe`. Le moteur WebView2 doit être installé et `WebView2Loader.dll` doit rester à côté de l’exécutable.

**Le ZIP que vous créez contient des informations privées et n’est pas chiffré.** Choisissez un dossier local protégé, hors synchronisation. Ne publiez ni le ZIP ni ses fichiers. Vérifiez aussi les libellés et les alias saisis librement.

## Premier essai avec les trois exemples fournis

1. Cliquez sur **Dossier**, choisissez `Exemples` et cochez les trois fichiers. Le bouton **Fichiers** permet aussi de les sélectionner ensemble.
2. Cliquez sur **Analyser la sélection**. Vérifiez les deux lieux proposés et le thème sombre. L’alias Campus rattache le code ZA au lieu Atelier / Est.
3. Dépliez **Sources reconnues**. Pour chaque lieu, le détail sous le nom indique la provenance et le résultat de la fusion.
4. Attribuez aussi ZA à Atelier Ouest et relancez l’analyse. Le doublon bloque l’export. Remplacez ce second code par BB et recommencez.
5. Cliquez sur **Exporter le ZIP**. L’atelier relit les fichiers cochés et compare le résultat et les choix à l’aperçu. Si la lecture échoue ou si le contenu à exporter a changé, relancez l’analyse. Choisissez un nom de fichier libre. L’atelier refuse les liens, les jonctions et le remplacement d’un ZIP existant.

## Fichiers acceptés

| Source | Données retenues |
| --- | --- |
| Sites et communes | CSV à points-virgules avec les colonnes `Type`, `Id`, `VilleId`, `Nom`, `Alias`, `Latitude`, `Longitude`. Les lignes Site sont reliées aux lignes Ville par leur identifiant. Séparez les alias par une barre verticale. Les deux coordonnées peuvent rester vides. Les adresses et contacts sont ignorés. |
| Sites et unités d’organisation | JSON avec `OUSite`, `Nom` et `OU`. L’atelier garde le nom de la première unité comme alias et écarte le reste du chemin. Il reconnaît les virgules échappées par `\,` ou `\2C`. Les entrées `TAGS` peuvent attribuer un code de deux lettres par correspondance littérale de `Site` et `Tag`. |
| Codes de sites | Export natif du référentiel de codes, schéma 1, avec `kind`, `version`, `sites` et `services`. Chaque entrée de `sites` associe un nom littéral `pattern` à un `code`. Les jokers et doublons font refuser le fichier entier. Le tableau `services` peut être vide. Ses entrées sont contrôlées mais ne sont pas exportées. |
| Préférences d’affichage | Export de préférences v1. Seul le thème `light`, `dark` ou `system` est repris. Les comptes, autres préférences et widgets restent exclus. |
| WAPTEXT | Référentiels `WAPTEXT-Sites-1` et configurations `WAPTEXT-Master-1`. Les fichiers d’affichage se chargent séparément dans la console. |

Utilisez les exports d’origine, sans modifier les identifiants de format. Les sources peuvent porter les extensions JSON, TXT ou CSV, en UTF-8 ou en UTF-16 LE avec marqueur. L’atelier accepte jusqu’à 32 fichiers cochés, 2 Mio par fichier et 6 Mio au total. Le résultat est limité à 250 lieux et 48 alias par lieu. Le fichier des sites doit occuper moins de 510 Kio.

## Résoudre un écart et reprendre le travail

- **Associer les sites** relie un nom de l’annuaire ou du référentiel de codes à un lieu du CSV. Pour les noms et alias identiques, la correspondance est automatique et ignore la casse. Une ambiguïté réclame une décision.
- **Sites en commun** permet de compléter les champs vides, garder la fiche existante ou remplacer ses valeurs par celles de la source suivante. Plusieurs thèmes détectés demandent un choix explicite.
- Chaque **code WAPT** contient de 1 à 8 lettres latines non accentuées ou chiffres. Un tiret exclut le lieu de la détection. Effacez le champ pour reprendre la valeur d’origine, puis relancez l’analyse.
- **Annuler un choix** permet de revenir sur les 24 dernières modifications des options, associations et codes. Changer les fichiers cochés conserve ces choix. Utilisez **Tout effacer** avant de changer d’organisation.

## Contenu du ZIP et utilisation dans WAPTEXT

| Fichier | Utilisation |
| --- | --- |
| `WAPTEXT-Master.json` | Rouvrez ce fichier dans l’atelier pour repartir des valeurs fusionnées. Il contient les sites et le thème éventuel. |
| `WAPTEXT-Choix.json` | Gardez ce fichier dans l’espace de préparation. Sélectionnez les nouvelles sources puis utilisez **Reprendre les choix**. Corrigez les associations et codes devenus obsolètes avant de réexporter. |
| `WAPTEXT-Sites.json` | Présent si des sites ont été retenus. Dans **Configuration → Sites et lieux**, exportez le référentiel existant avant tout remplacement intégral. Importez le fichier, contrôlez l’aperçu et confirmez. |
| `WAPTEXT-Affichage.json` | Présent si un thème a été retenu. Dans **Configuration → Réglages et transferts**, sélectionnez **Affichage**. L’import applique le thème et remet le volet initial sur « aucun ». |
| `LISEZ-MOI.txt` | Mode d’emploi à conserver avec l’archive. |

Le format `WAPTEXT-Choix-1` conserve uniquement `format`, `policy` (complete, keep ou replace), `theme` (auto, light, dark ou system), `links` (nom du site vers lieu du CSV) et `codes` (libellé vers code ou tiret). L’atelier refuse les champs inconnus ou dupliqués dans ce fichier. Les documents originaux et leurs chemins ne sont pas inclus dans le ZIP.

Pour proposer des valeurs initiales communes, un administrateur peut placer uniquement `WAPTEXT-Master.json` dans `%ProgramData%\WAPTEXT`. Réservez l’écriture aux administrateurs et donnez la lecture aux utilisateurs concernés. Rouvrez la console et vérifiez **Configuration → Entreprise**. Les préférences du profil restent prioritaires. Retirer le fichier rétablit les valeurs intégrées au prochain démarrage pour les profils sans préférences. L’atelier ne modifie ni les droits ni l’annuaire.

## Vérification en développement

Depuis le dossier `Atelier`, lancez `cargo test --locked` puis `cargo build --release --locked`. Pour tester l’interface hors Windows, construisez aussi le harnais avec `cargo build --locked`, puis exécutez `node test-interface.js` avec les dépendances de test installées. Les variables `WX_CONFIG_TEST_BIN` et `CHROME` permettent de spécifier les chemins du harnais et du navigateur. Le parcours vérifie notamment les conflits de codes, la reprise des choix, le refus d’un fichier modifié et l’export du référentiel de codes. La boîte d’enregistrement native relève de la recette Windows.

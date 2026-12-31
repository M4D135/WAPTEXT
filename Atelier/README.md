# WAPTEXT Config 1.1.12

L’atelier est inclus dans **WAPTEXT-3.5-29-Portable-x64.zip**. Extrayez tout le ZIP dans un dossier Windows local accessible en écriture. Ouvrez `Config/WAPTEXT-Config.exe` pour préparer les lieux, les codes, la préproduction et le thème sans connexion au serveur WAPT. L’analyse peut compléter les codes en consultant l’annuaire du domaine Windows en lecture seule. Laissez le chargeur `WebView2Loader.dll` à côté de l’exécutable et conservez les licences. Le moteur WebView2 doit être disponible sur le poste.

Pour modifier directement le dossier portable, ouvrez plutôt `WAPTEXT.exe` à la racine et choisissez **Configuration → Configuration portable**. La console enregistre chaque réglage validé à côté de cet exécutable. L’atelier sert à préparer un nouveau fichier séparément et conserve les fichiers existants.

**Les exports JSON et ZIP sont privés et non chiffrés.** Choisissez un dossier local protégé, hors synchronisation. Ne publiez ni les sources ni les fichiers exportés. Vérifiez aussi les libellés et les alias saisis librement.

## Premier essai avec les trois exemples fournis

1. Cliquez sur **Dossier**, choisissez `Config/Exemples` dans le dossier extrait et cochez les trois fichiers. Le bouton **Fichiers** permet aussi de les sélectionner ensemble.
2. Cliquez sur **Analyser la sélection**. Vérifiez les deux lieux proposés et le thème sombre. L’alias Campus rattache le code ZA au lieu Atelier / Est. Le filtre **Préproduction** isole ce lieu, avec le service de préproduction 004 et le code de service 015 au catalogue. Décochez le filtre pour revoir les deux lieux.
3. Dépliez **Sources reconnues**. Pour chaque lieu, le détail sous le nom indique la provenance et le résultat de la fusion.
4. Attribuez aussi ZA à Atelier Ouest et relancez l’analyse. Le doublon bloque l’export. Remplacez ce second code par BB et recommencez.
5. Cliquez sur **Créer WAPTEXT-Master.json**. Dans **Enregistrer sous**, le nom `WAPTEXT-Master.json` est prérempli. Gardez ce nom et choisissez un dossier local de test où ce fichier est absent. L’atelier écrit le JSON, le ferme et le relit pour comparer les octets au contenu préparé.
6. Dans **Vérification**, le bloc **Fichier relu et vérifié** indique le chemin complet et la taille en octets. Cliquez dans le champ du chemin puis appuyez sur **Ctrl+C** pour le copier. **Ouvrir le dossier** affiche le fichier sélectionné dans l’Explorateur.
7. Si vous souhaitez aussi conserver les choix et les fichiers à importer séparément, cliquez sur **Exporter le ZIP** et choisissez un nom libre. Cette archive privée contient le même fichier maître pour un aperçu identique. Le chemin et la taille apparaissent après la même vérification.

Avant chaque export, l’atelier relit les fichiers cochés et compare le résultat et les choix à l’aperçu. Si la lecture échoue ou si le contenu à exporter a changé, relancez l’analyse. L’atelier refuse les liens, les jonctions et le remplacement d’un fichier existant. Une annulation permet de choisir une autre destination.

## Choisir les sources sur Windows

Les boutons **Fichiers**, **Dossier** et **Reprendre les choix** ouvrent le sélecteur Windows rattaché à la fenêtre du préparateur. **Fichiers** accepte plusieurs documents en une seule fois ou par ajouts successifs. Les documents proposés par **Dossier** restent décochés. Une annulation conserve la sélection et l’aperçu. Utilisez un dossier local et des fichiers ordinaires, sans lien ni jonction. Le préparateur accepte jusqu’à 32 documents cochés de 2 Mio chacun et 6 Mio au total. Il relit les documents cochés avant l’export.

Un fichier `WAPTEXT-Master.json` enregistré par la console peut être refusé comme source. Dans ce cas, ouvrez **Configuration → Sites et lieux** dans la console, exportez les sites, puis choisissez le fichier obtenu.

## Vérifier les codes des lieux

Sélectionnez le fichier des lieux et la configuration des codes. Lancez **Analyser la sélection**. Le bilan **Codes des lieux** compte uniquement les lieux du fichier géographique. Cliquez sur **sans code** pour afficher les correspondances manquantes.

Les noms et alias du fichier géographique et de la configuration des codes se correspondent sans tenir compte de la casse, des accents, des espaces ni de la ponctuation. Un même lieu cité deux fois dans un fichier est refusé et le message le nomme. Dans un CSV simple, les colonnes `Latitude` et `Longitude` sont lues et les lignes entièrement vides sont ignorées.

Le lecteur conserve le code explicite d’une fiche. Il compare ensuite les noms et alias aux libellés de la configuration, puis aux motifs de sites. Un nom exact prime sur un motif. Les codes et les services trouvés sont enregistrés dans le fichier maître. Les motifs et les libellés de services restent dans leurs fichiers d’origine. Un site ordinaire sans correspondance reste sans code.

**Codes provenant de l’annuaire.** Si la configuration contient des racines `OUSite` du domaine du poste Windows, l’analyse des deux fichiers lit automatiquement les unités d’organisation (OU) directement sous ces racines. Elle rapproche les OU des lieux par nom ou alias. Les sous-unités de services restent hors de cette lecture.

Lorsqu’aucun code explicite, nom exact ou motif ne donne le code d’une OU de site ordinaire, l’atelier lit son suffixe alphabétique selon `NamingConvention.Widths.Site` (1 à 4 lettres, 2 par défaut). Par exemple, l’OU fictive `AgenceMN` donne **MN**. Cette règle exclut l’OU de préproduction, ses alias techniques et les noms tirés du seul fichier des lieux.

Pour rester hors ligne, décochez **Lire les OU de sites du domaine Windows** avant de lancer l’analyse. Si le domaine diffère ou si l’annuaire est inaccessible, vérifiez le bilan. Vous pouvez exporter les correspondances trouvées dans les fichiers ou relancer l’analyse sur un poste du domaine disposant des droits de lecture. Le JSON et le ZIP conservent les codes résolus sans les chemins d’annuaire. Aucun troisième fichier n’est nécessaire.

## Vérifier les rattachements

La configuration des codes et de préproduction peut être importée seule ou avec le CSV des sites. Le lecteur reconnaît la configuration brute et l’enveloppe d’export de schéma 1. Il rapproche les tags littéraux et les sites déclarés. Si l’unité de préproduction se trouve sous un site identifié par son code, son code est rattaché à ce site. Les chemins d’annuaire restent exclus du fichier maître.

**Premier import dans un dossier vierge.** Sélectionnez les lieux et la configuration de préproduction, dans un ordre quelconque. Si la configuration ne désigne pas de parent, un seul lieu nommé ou identifié par un alias exact « Siège », « Siège social » ou « Maison mère » peut recevoir la préproduction. Son code déclaré prime. À défaut, l’atelier utilise le début du nom du lieu, de même longueur que le code alphabétique de préproduction (au moins deux lettres). Ce préfixe doit être unique parmi les noms et alias et ne pas entrer en conflit avec un code existant. Vérifiez le lien affiché avant l’export. Si votre convention est différente, indiquez une autre destination. Aucun autre lieu ne reçoit de code par préfixe.

**Réimport sans ressaisie.** Si les fichiers identifient la préproduction mais omettent son rattachement, l’atelier consulte le fichier maître du dossier portable. Il reprend la destination enregistrée pour ce code et affiche le lien dans l’aperçu. Vérifiez **Avec rattachements**, puis créez le JSON ou le ZIP. Les deux exports incluent le lien sans modifier le fichier actif. Les autres sites, les coordonnées, le thème et les réglages de ce dernier restent exclus.

L’atelier lit uniquement `WAPTEXT-Master.json` à la racine de la distribution, avec le marqueur `WAPTEXT.portable` et l’exécutable dans `Config`. Les versions 1 à 3 du fichier actif sont acceptées pour cette reprise. Un site de destination absent des sources peut être créé à partir de son code. Un rattachement explicite dans les sources, ou une liste de codes rattachés explicitement vide sur la destination, reste prioritaire.

Pour indiquer une autre destination ou la définir si elle manque, saisissez son code dans **Rattacher la préproduction au site**, puis relancez l’analyse. **Retirer le choix** rétablit la détection automatique. Les codes en conflit, les chaînes et les cycles bloquent l’export. Utilisez un dossier portable vierge si vous préparez des fichiers pour une autre organisation.

Les rattachements sont inclus dans la rubrique `sites` du fichier maître, dans la liste `linkedCodes` de la destination. Le ZIP contient le même fichier. Aucun fichier de rattachement complémentaire n’est nécessaire.

## Utiliser le fichier unique avec WAPTEXT 3.5-29

Si vous distribuez une copie préconfigurée depuis un partage réseau, fermez la console et copiez d’abord **tout le dossier** sur un disque local accessible en écriture. Lancez la copie de `WAPTEXT.exe`. L’exécution depuis le partage ou un lecteur réseau mappé bloque la lecture et la mise à jour de la configuration portable. Un panneau de consultation peut rester ouvert pendant cette session sans modifier le fichier.

1. Fermez la console. Repérez la racine du dossier extrait, au même niveau que `WAPTEXT.exe`, `waptext-cli.exe` et `WAPTEXT.portable`. Sauvegardez en lieu sûr le fichier maître déjà présent avant de le remplacer.
2. Placez `WAPTEXT-Master.json` à cette racine, en dehors du sous-dossier `Config`. Vous pouvez aussi créer directement le fichier dans la racine si celle-ci ne contient encore aucun fichier de ce nom. Seul le JSON est nécessaire à la console. Gardez les sources et le fichier de choix dans votre espace de préparation.
3. Lancez `waptext-cli.exe --config` depuis la racine pour vérifier la source active. Rouvrez `WAPTEXT.exe` et contrôlez les sites et la préproduction. Les rubriques du JSON portable sont prioritaires. Chaque modification validée dans la console met à jour le fichier sur place. Avec le marqueur `WAPTEXT.portable` seul, la première validation crée le JSON.
4. Pour partager un dossier préconfiguré, fermez la console et copiez le dossier complet sur un canal privé autorisé. Pour revenir en arrière, fermez-la et rétablissez la sauvegarde du fichier maître.

**Conservez les paramètres avancés existants.** L’atelier prépare des fichiers `WAPTEXT-Master-1`. Une sauvegarde de la console peut évoluer vers le format 2 ou 3. Quand l’atelier consulte le fichier maître pour retrouver un rattachement, il lit uniquement les sites. Remplacer ce fichier par un export de l’atelier ferait perdre les règles de lecture, les widgets et les tableaux de supervision avec leurs présentations.

Pour ajouter des lieux en conservant ces réglages, extrayez `WAPTEXT-Sites.json` du ZIP de l’atelier. Dans **Configuration → Sites et lieux → Importer des sites**, choisissez **Compléter les champs vides et les alias**. Pour distribuer aussi les tableaux préparés dans **Parc → Supervision**, créez ensuite la copie depuis **Configuration → Configuration portable** dans la console. Vérifiez les titres avant diffusion. Seules les compositions suivent la configuration, les chiffres dépendent du relevé ouvert.

L’atelier ne modifie ni les droits ni l’annuaire et ne renomme aucun poste. Les valeurs communes de `%ProgramData%\WAPTEXT` servent de valeurs par défaut en l’absence de configuration portable. Les préférences du profil priment alors sur ces valeurs communes.

## Fichiers acceptés

| Source | Données retenues |
| --- | --- |
| Sites et communes | CSV à points-virgules avec les colonnes `Type`, `Id`, `VilleId`, `Nom`, `Alias`, `Latitude`, `Longitude`. Les lignes Site sont reliées aux lignes Ville par leur identifiant. Si tous les identifiants sont vides, la colonne `VilleId` contient le nom de la commune. Séparez les alias par une barre verticale. Les deux coordonnées peuvent rester vides. Les adresses et contacts sont ignorés. |
| Autres fichiers de lieux | Tableau simple `Site` et `Termes de détection`, alias encodés ou export JSON avec `Settings.Cities`. Seuls les noms, communes, alias et coordonnées des sites sont conservés. |
| Sites et unités d’organisation | JSON avec `OUSite` (`Nom`, `OU`) ou `V2DirectorySites` (`Name`, `Code`, `OU`). L’atelier rapproche les entrées portant le même chemin. Il garde le nom de la première unité comme alias et écarte le reste du chemin. Il reconnaît les virgules échappées par `\,` ou `\2C`. Dans `TAGS`, chaque règle associe un nom ou motif `Site` au code `Tag`. Le code explicite du lieu reste prioritaire, suivi du nom ou de l’alias exact puis du motif le plus précis. |
| Renommage et préproduction | Les codes de `NameCatalogue` sont reliés au site par `Site` et `Service`. Les motifs techniques des tags peuvent identifier la préproduction si leurs codes concordent. Les services de `ReferenceData.ServiceLabels` sont lus sans conserver leur libellé. Les sections `OUBase` et `CONF` indiquent le site et le service de préproduction. |
| Codes de sites | Export natif du référentiel de codes, schéma 1, avec `kind`, `version`, `sites` et `services`. Chaque entrée de `sites` associe un nom ou motif `pattern` à un `code`. Les motifs à jokers exigent un fichier de lieux. Une règle en double ou un code attribué à deux lieux bloque la fusion. Le tableau `services` peut être vide. Seuls les codes de services reliés à un site sont repris. Les noms de services ne sont pas exportés. |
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

- Ouvrez **Associations manuelles** pour relier deux fiches du même lieu portant des noms différents. Pour les noms et alias identiques, aux accents et à la ponctuation près, la correspondance est automatique. Une ambiguïté réclame une décision.
- **Sites en commun** permet de compléter les champs vides, garder la fiche existante ou remplacer ses valeurs par celles de la source suivante. Plusieurs thèmes détectés demandent un choix explicite.
- Chaque **code du site** contient de 1 à 8 lettres latines non accentuées ou chiffres. Un tiret exclut le lieu de la détection. Effacez le champ pour reprendre la valeur d’origine, puis relancez l’analyse.
- **Annuler un choix** permet de revenir sur les 24 dernières modifications des options, associations et codes. Changer les fichiers cochés conserve ces choix. Utilisez **Tout effacer** avant de changer d’organisation.

## Contenu de l’export ZIP privé de l’atelier

| Fichier | Utilisation |
| --- | --- |
| `WAPTEXT-Master.json` | Rouvrez ce fichier dans l’atelier pour repartir des valeurs fusionnées. Il contient les sites, leurs règles de nommage et le thème éventuel. |
| `WAPTEXT-Choix.json` | Gardez ce fichier dans l’espace de préparation. Sélectionnez les nouvelles sources puis utilisez **Reprendre les choix**. Corrigez les associations et codes devenus obsolètes avant de réexporter. |
| `WAPTEXT-Sites.json` | Présent si des sites ont été retenus. Dans **Configuration → Sites et lieux**, exportez le référentiel existant avant tout remplacement intégral. Importez le fichier, contrôlez l’aperçu et confirmez. |
| `WAPTEXT-Affichage.json` | Présent si un thème a été retenu. Dans **Configuration → Réglages et transferts**, sélectionnez **Affichage**. L’import applique le thème et remet le volet initial sur « aucun ». |
| `LISEZ-MOI.txt` | Mode d’emploi à conserver avec l’archive. |

Le format `WAPTEXT-Choix-1` conserve uniquement `format`, `policy` (complete, keep ou replace), `theme` (auto, light, dark ou system), `links` (nom du site vers lieu du CSV) et `codes` (libellé vers code ou tiret), ainsi que `preprodLink` si vous avez choisi une destination manuellement. L’atelier refuse les champs inconnus ou dupliqués dans ce fichier. Les documents originaux et leurs chemins ne sont pas inclus dans le ZIP.

## Vérification en développement

Conservez l’arborescence du dépôt, car l’atelier et la console partagent le lecteur des règles de nommage dans `Rust/src/studio/locations`. Depuis le dossier `Atelier`, lancez `cargo test --locked` puis `cargo build --release --locked`. Pour tester l’interface hors Windows, construisez aussi le harnais avec `cargo build --locked`, puis exécutez `node test-interface.js` avec les dépendances de test installées. Les variables `WX_CONFIG_TEST_BIN` et `CHROME` permettent de spécifier les chemins du harnais et du navigateur. Le parcours vérifie notamment les conflits de codes, la reprise des choix, le refus d’un fichier modifié, les règles de préproduction, l’annulation et les deux formats d’export. Les tests Rust comparent les octets du fichier maître dans les deux exports et vérifient le refus d’écrasement. Les dialogues natifs relèvent de la recette Windows.

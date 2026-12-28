# WAPTEXT Config 1.1

Préparateur indépendant de WAPTEXT. Ouvrez WAPTEXT-Config.exe avec son chargeur WebView2 x64 dans le même dossier. Le runtime Microsoft Edge WebView2 doit être installé. L’atelier fonctionne sans WAPT, sans accès au domaine et sans compte administrateur.

## Premier essai

1. Cliquez sur **Dossier**, choisissez le dossier Exemples et cochez ses trois fichiers. Vous pouvez aussi utiliser **Fichiers** pour choisir plusieurs documents.
2. Cliquez sur **Analyser la sélection**. Vérifiez le thème sombre et les deux lieux. Le code ZA de Campus revient au site Atelier / Est via son alias.
3. Donnez aussi le code ZA à Atelier Ouest et relancez l’analyse. L’export doit être bloqué. Remplacez-le par BB et recommencez.
4. Dépliez **Sources reconnues** pour voir les éléments retenus et ignorés. Sur chaque ligne, le détail sous le nom du lieu indique la source, le rapprochement et le résultat de la fusion.
5. Cliquez sur **Exporter le ZIP**. L’atelier relit les sources cochées et recalcule la projection et les choix. Une lecture impossible ou une différence dans ce qui serait exporté impose une nouvelle analyse. Choisissez un nouveau nom sur un disque local hors dossiers synchronisés. L’atelier ne remplace jamais un ZIP existant.

## Reprendre une préparation

- Pour reprendre uniquement les valeurs fusionnées, sélectionnez **WAPTEXT-Master.json** extrait du ZIP. Il contient les sites et le thème.
- Pour refaire la fusion sur des sources actualisées, sélectionnez ces sources puis utilisez **Reprendre les choix** avec **WAPTEXT-Choix.json** extrait du ZIP. Ce fichier est distinct des sources. Il est réservé à la préparation locale.
- Contrôlez les liens Pesto → GLPI Pilot et les codes manuels avant validation. Les associations utilisent les libellés exacts. Si un nom disparaît, l’export est suspendu. Retirez le lien ou le code devenu obsolète et associez le nouveau nom.
- **Annuler un choix** remonte les 24 dernières modifications d’options, d’associations et de codes de la session. Un changement de sélection conserve ces choix. Utilisez **Tout effacer** avant de changer d’organisation.

Le format **WAPTEXT-Choix-1** contient exclusivement `format`, `policy` (complete, keep ou replace), `theme` (auto, light, dark ou system), `links` (nom Pesto vers nom GLPI Pilot) et `codes` (nom du lieu vers code ou tiret). Les champs inconnus, les clés dupliquées et les valeurs non conformes sont refusés. Aucun chemin source ou document original ne figure dans le ZIP. Les libellés restent privés.

## Formats reconnus

- **GLPI Pilot** lit un CSV à points-virgules, y compris les champs entre guillemets. Les colonnes requises sont Type, Id, VilleId, Nom, Alias, Latitude et Longitude. Les deux coordonnées peuvent être vides. Les valeurs d’alias sont séparées par une barre verticale.
- **Pesto** lit un objet JSON avec OUSite, Nom et OU. Les codes viennent de TAGS avec Site et Tag littéraux. L’atelier conserve le nom de l’unité de site comme alias et écarte le reste du chemin. Les virgules échappées dans le nom d’unité sont reconnues sous les formes `\,` et `\2C`. Les autres échappements et les noms composites sont refusés. Les codes d’origine à deux lettres sont reconnus. Aucune exécution d’un script de configuration.
- **Domenia** lit le thème light, dark ou system de domenia.preferencesExport version 1. Les autres paramètres et les comptes sont exclus.
- **WAPTEXT** relit WAPTEXT-Sites-1 et WAPTEXT-Master-1. Les fichiers d’affichage de la console se chargent séparément dans WAPTEXT.

Fichiers JSON, TXT ou CSV, en UTF-8 ou UTF-16 LE avec marqueur. Maximum 32 entrées de 2 Mio et 6 Mio au total, 250 lieux et 48 alias par lieu. Les noms et les alias identiques sont rapprochés sans tenir compte de la casse. Une ambiguïté réclame une décision. Vérifiez les informations exportées, y compris les noms et alias libres. Les données restent privées. Le ZIP n’est pas chiffré.

## Utilisation dans WAPTEXT

Le ZIP contient le master, les choix et, selon les rubriques disponibles, WAPTEXT-Sites.json et WAPTEXT-Affichage.json. Ces derniers se chargent dans **Sites et lieux** et **Réglages et transferts**. Le second active le thème et remet le volet initial sur « aucun ».

Avec l’édition générique dotée de Rust/src/master.rs, l’équipe de déploiement peut distribuer uniquement WAPTEXT-Master.json dans %ProgramData%\\WAPTEXT via un paquet de configuration interne distinct. Réservez l’écriture aux administrateurs et donnez la lecture aux utilisateurs concernés. Rouvrez l’application et vérifiez **Entreprise**. Les données et choix de chaque profil restent prioritaires. Le retrait du fichier rétablit les valeurs intégrées pour les profils sans préférences. Ni le profil, ni la connexion, ni l’annuaire ne sont modifiés par l’atelier.

## Développement

Dans Atelier, lancez cargo test --locked puis cargo build --release --locked. Le moteur fonctionne sans interface sous Linux pour la recette. Le test test-interface.js s’exécute avec Node, Playwright et Chromium après cargo build --locked. Le parcours simule aussi une modification des données entre l’aperçu et l’export. La variable WX_CONFIG_TEST_BIN permet de choisir le binaire du harnais hors Windows. La boîte d’enregistrement Win32 reste à vérifier sous Windows.

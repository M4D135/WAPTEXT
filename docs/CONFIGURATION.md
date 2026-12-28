# Configurer et distribuer WAPTEXT

Le menu **Configuration** réunit le client WAPT, le pack de configuration, le profil d’entreprise, les sites et lieux, les réglages et transferts, les comptes et le menu WAPT. Les choix s’appliquent séparément. Un changement de carte ne modifie aucune unité d’organisation.

## Retrouver un client installé ailleurs

1. Dans **Client WAPT**, cliquez sur **Actualiser**. WAPTEXT consulte le chemin du service local, puis la valeur `InstallLocation` de `wapt_is1` dans les deux vues du registre machine. Il essaie ensuite les dossiers usuels. Cette lecture fonctionne aussi lorsque le service est arrêté. Les erreurs d’accès et les chemins refusés sont distingués d’une absence de client.
2. En cas d’installation hors des emplacements détectés, cliquez sur **Choisir wapt-get.exe…**. Sélectionnez le fichier original sur un disque local. Windows doit pouvoir vérifier sa signature. Les partages, les lecteurs réseau, les jonctions et les raccourcis sont refusés. Le choix reste en mémoire pour cette session. Une modification du fichier impose une nouvelle sélection.
3. **Vérifier la version et les commandes** appelle uniquement `--version` et `--help`. Une version inconnue ou trop ancienne peut expliquer l’indisponibilité des actions signées. La présence de `trigger-action` et `list-hosts` ne prouve ni le droit d’agir, ni la validité d’un certificat.
4. Si nécessaire, relancez la détection du profil de connexion. WAPTEXT peut retrouver le fichier de configuration de l’agent à côté du client. Vérifiez le serveur et les certificats avant toute connexion. Le profil déjà enregistré conserve la priorité. **Revenir à la détection** oublie le choix manuel.

Le nom de l’exécutable est imposé par le sélecteur. Aucun parcours du disque ni exécution à partir du dossier courant. La détection utilise les conventions de [localisation de l’installation Windows](https://www.wapt.fr/apidoc/wapt-2.6/windows/_modules/setuphelpers_windows.html#get_app_install_location) et de [configuration de l’agent](https://www.wapt.fr/fr/doc-2.6/wapt-advanced-configuration.html).

## Choisir les données transférables

| Rubrique | Comportement |
| --- | --- |
| Apparence et graphiques | Applique les préférences prises en charge au démarrage des nouveaux profils. |
| Filtres enregistrés | Transmet les critères structurés compatibles. WAPTEXT reconstruit les titres. |
| Sites, alias et coordonnées | Transporte le référentiel actif et propose aussi un fichier autonome pour **Sites et lieux**. Vérifiez le caractère confidentiel des libellés, codes et coordonnées. |
| Lecture des codes de sites | Transmet le mode de lecture, la position et la largeur du code. Le domaine reste celui du poste. |
| Serveur HTTPS | Disponible sur une session connectée, sur choix explicite. Accepte une origine HTTPS sans identifiants, chemin, requête ni fragment. Elle sert de valeur de départ en l’absence de profil et de configuration locale détectée. |
| Widgets | Disponibles sur une session connectée. Seuls les widgets transférables sont proposés à l’import dans le compte destinataire. |

Les comptes, mots de passe, clés, certificats, jetons, chemins privés, unités d’organisation, droits, historiques, sélections de postes et scripts restent exclus. Les textes saisis dans les champs des sites sont conservés. Ne saisissez jamais d’identifiant confidentiel dans ces champs.

## Créer le ZIP privé

1. Ouvrez **Pack de configuration** et cochez les rubriques voulues. Les sites et le serveur demandent un choix explicite.
2. Cliquez sur **Vérifier le contenu**. Relisez le nombre de filtres, de widgets et de sites ainsi que la liste des fichiers. Les rubriques dépendent des choix et des données disponibles.
3. Cliquez sur **Créer le ZIP…** et choisissez un dossier privé vide. WAPTEXT relit les réglages et vérifie le compte avant l’écriture. Une modification du contenu impose un nouvel aperçu. Le fichier `WAPTEXT-Configuration-3.5-2.zip` ne remplace jamais une archive existante.
4. Contrôlez le ZIP et sa provenance. Les empreintes de `SHA256.txt` permettent de vérifier les fichiers extraits. Elles n’authentifient pas l’expéditeur. Le ZIP n’est pas chiffré. Distribuez-le séparément du Setup, sur un canal interne autorisé. Gardez-le hors des sources et des releases publiques.

## Appliquer et revenir en arrière

- **Postes préconfigurés**. Après validation, un administrateur sauvegarde le fichier éventuel puis place `WAPTEXT-Master.json` dans `%ProgramData%\WAPTEXT`. Réservez l’écriture aux administrateurs et accordez aux utilisateurs la lecture. Rouvrez la console et contrôlez l’état indiqué dans **Entreprise**. Les réglages déjà présents dans le profil restent prioritaires. Le fichier maître est facultatif. Un pack de widgets seuls ne le contient pas.
- **Import individuel**. Dans **Réglages et transferts**, chargez `WAPTEXT-Affichage.json` et validez l’aperçu. Connectez-vous auparavant si le fichier contient des widgets. Dans **Sites et lieux**, chargez `WAPTEXT-Sites.json`, vérifiez les conflits et le mode de fusion, puis actualisez le parc.
- **Retour arrière**. Rétablissez le fichier maître sauvegardé ou retirez celui ajouté, puis rouvrez WAPTEXT. Pour des profils déjà enregistrés ou ayant effectué un import manuel, réimportez séparément leurs sauvegardes. Retirer le fichier maître ne supprime pas leurs préférences.

Le lecteur prend en charge les formats `WAPTEXT-Master-1` et `WAPTEXT-Master-2`. Un fichier maître de plus de 1 Mio, ambigu ou contenant des rubriques inconnues est refusé. Pour fusionner des sources différentes, [WAPTEXT Config](../Atelier/README.md) prépare les lieux et le thème au format 1. Pour reprendre les lieux d’un pack au format 2 dans cet atelier, ouvrez le fichier de sites autonome. Les correspondances de noms avec jokers, les services et les règles de renommage restent hors import.

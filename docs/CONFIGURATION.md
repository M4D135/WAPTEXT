# Sites et configuration portable

[**Télécharger la version portable pour Windows x64**](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-3/WAPTEXT-3.5-3-Portable-x64.zip)

Extrayez le ZIP complet. Lancez `WAPTEXT.exe` et ouvrez **Configuration → Configuration portable**. Aucun serveur ni droit administrateur n’est requis pour réunir les fichiers dans un dossier local accessible en écriture.

1. Dans **Sites et communes**, importez votre CSV. Dans **Codes et préproduction**, importez le fichier de configuration JSON ou TXT. Les deux boutons fonctionnent dans les deux sens.
2. Contrôlez les lignes fusionnées. Cliquez sur **Exporter la configuration…** et choisissez le dossier de l’application. Si un fichier du même nom existe déjà, sauvegardez-le ailleurs ou exportez dans un dossier vide.
3. Relancez WAPTEXT. Pour distribuer la même configuration, copiez le dossier portable complet avec `WAPTEXT-Master.json` à côté de `WAPTEXT.exe`. Les fichiers d’origine restent chez vous.

### Faire un essai

Les deux exemples [cartographie.csv](../Atelier/Exemples/cartographie.csv) et [parametres.txt](../Atelier/Exemples/parametres.txt) sont fictifs. L’alias Campus rattache le code ZA à Atelier / Est. L’aperçu doit montrer deux sites dont un en préproduction. Son service de préproduction est **004** et son service au catalogue **015**. Les zéros initiaux sont conservés.

Le rapprochement utilise les libellés, les alias littéraux et les codes uniques. Le référentiel accepte 250 sites au maximum, dont un seul désigné pour la préproduction. Les correspondances ambiguës sont refusées. **Changer le fichier** remplace une source et **Retirer** l’enlève. Une erreur laisse la sélection précédente intacte. Dès qu’une source est choisie, seuls les sites des fichiers retenus partent à l’export. Pour intégrer d’abord des sites au référentiel existant, passez par **Sites et lieux** et vérifiez le mode de fusion.

Le logiciel sait lire la configuration brute et son enveloppe d’export au schéma 1. Les entrées `OUSite`, `V2DirectorySites` et `TAGS` fournissent les correspondances. `OUBase` identifie la préproduction. Dans `CONF`, la valeur `PreprodSite` indique le **service** associé. `NameCatalogue` fournit les codes de services. Les chemins d’annuaire servent au rapprochement puis sont écartés. Les règles à jokers, les scripts et les opérations sur l’annuaire ne sont pas repris. L’empreinte déclarée dans un export source ne prouve pas sa provenance. Utilisez des fichiers de confiance.

## Vérifier le chargement

Dans le dossier de l’application, lancez `waptext-cli.exe --config` ou `waptext-cli.exe --json --config`. La réponse indique l’origine, le nombre de sites, de sites en préproduction et de widgets portables, sans leur contenu. Un fichier refusé donne le code 4. Le bas de **Configuration portable** indique aussi la source active.

| Ordre | Source | Portée |
| --- | --- | --- |
| 1 | `WAPTEXT-Master.json` près du programme | Les sites fournis, les règles de lecture des codes et les rubriques d’affichage fournies prennent la priorité. |
| 2 | `WAPTEXT-Configuration-3.5-2.zip`, puis `WAPTEXT-Configuration.zip` au même endroit | Compatibilité avec les packs privés. Lecture du fichier maître à la racine, sans extraction. |
| 3 | `%ProgramData%\WAPTEXT\WAPTEXT-Master.json` | Valeurs communes par défaut. Les choix du profil restent prioritaires. Réservez l’écriture aux administrateurs. |

La recherche s’arrête au premier fichier présent, y compris si sa validation échoue. Contrôlez le fichier signalé avant de relancer. Le lecteur accepte les formats 1 à 3 et limite le JSON à 1 Mio. Il refuse les chemins réseau, les liens, les fichiers ambigus et les champs inconnus du format maître. Un dossier de démarrage différent ne modifie pas la recherche.

**Pour conserver des changements**, réexportez les sites et réglages d’affichage fournis par le fichier portable avant de fermer la console. Leur copie de travail reste en mémoire. Les rubriques absentes et les paramètres de connexion suivent le fonctionnement local habituel. Le fichier d’origine reste intact. Pour revenir au profil local, fermez la console, retirez les fichiers portables et relancez-la.

## Réglages facultatifs

Dépliez **Autres réglages et export ZIP** pour ajuster les rubriques. L’apparence, les graphiques, les filtres compatibles et la lecture des codes de sites sont proposés par défaut. Les widgets transférables sont proposés si le compte actif en possède. Le format 3 les transporte sans identité. Les résultats des rapports restent exclus. L’adresse HTTPS du serveur est facultative et exige un choix explicite. Le profil de connexion existant est conservé. En l’absence de profil et de serveur détecté, validez l’adresse suggérée avant la connexion.

Pour un transfert partiel, **Préparer un ZIP avec fichiers séparés** affiche le contenu. Cliquez sur **Créer le ZIP…**. Les fichiers de sites et d’affichage peuvent être repris séparément dans **Sites et lieux** et **Réglages et transferts**. [WAPTEXT Config](../Atelier/README.md) offre aussi une préparation autonome du référentiel et du thème.

**Gardez les exports privés.** Le JSON et le ZIP ne sont pas chiffrés. Les libellés, les coordonnées, les codes, les références de paquets et l’adresse du serveur choisie peuvent être confidentiels. Contrôlez-les avant diffusion. Comptes, mots de passe, certificats, clés, droits, historique et scripts ne font pas partie des rubriques exportables. Les empreintes du ZIP servent à vérifier les octets. Distribuez le dossier préconfiguré uniquement sur un canal interne autorisé.

## Retrouver un client installé ailleurs

1. Dans **Client WAPT**, cliquez sur **Actualiser**. WAPTEXT consulte le chemin du service local, puis la valeur `InstallLocation` de `wapt_is1` dans les deux vues du registre machine. Il essaie ensuite les dossiers usuels. Cette lecture fonctionne aussi lorsque le service est arrêté. Les erreurs d’accès et les chemins refusés sont distingués d’une absence de client.
2. En cas d’installation hors des emplacements détectés, cliquez sur **Choisir wapt-get.exe…**. Sélectionnez le fichier original sur un disque local. Windows doit pouvoir vérifier sa signature. Les partages, les lecteurs réseau, les jonctions et les raccourcis sont refusés. Le choix reste en mémoire pour cette session. Une modification du fichier impose une nouvelle sélection.
3. **Vérifier la version et les commandes** appelle uniquement `--version` et `--help`. Une version inconnue ou trop ancienne peut expliquer l’indisponibilité des actions signées. La présence de `trigger-action` et `list-hosts` ne prouve ni le droit d’agir, ni la validité d’un certificat.
4. Si nécessaire, relancez la détection du profil de connexion. WAPTEXT peut retrouver le fichier de configuration de l’agent à côté du client. Vérifiez le serveur et les certificats avant toute connexion. Le profil déjà enregistré conserve la priorité. **Revenir à la détection** oublie le choix manuel.

Le nom de l’exécutable est imposé par le sélecteur. Aucun parcours du disque ni exécution à partir du dossier courant. La détection utilise les conventions de [localisation de l’installation Windows](https://www.wapt.fr/apidoc/wapt-2.6/windows/_modules/setuphelpers_windows.html#get_app_install_location) et de [configuration de l’agent](https://www.wapt.fr/fr/doc-2.6/wapt-advanced-configuration.html).

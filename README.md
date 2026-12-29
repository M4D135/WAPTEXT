# WAPTEXT

## [⬇ Télécharger WAPTEXT 3.5-6 · ZIP portable Windows x64](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-6/WAPTEXT-3.5-6-Portable-x64.zip)

Extrayez **tout le ZIP** dans un dossier local accessible en écriture et lancez **`WAPTEXT.exe`**. La console, la ligne de commande et WAPTEXT Config sont réunies dans ce dossier. Aucun programme d’installation à lancer. Le moteur Microsoft Edge WebView2 Evergreen est requis. Les exécutables sont non signés.

[Empreinte SHA-256](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-6/SHA256.txt) · [Notes de version](https://github.com/M4D135/WAPTEXT/releases/tag/v3.5-6) · [Guide du technicien](https://github.com/M4D135/WAPTEXT/blob/v3.5-6/GUIDE.txt) · [Recette Windows](https://github.com/M4D135/WAPTEXT/blob/v3.5-6/docs/RECETTE-WINDOWS.md)

### Réimporter les sites puis exporter sans ressaisir le rattachement

1. Dans **Configuration → Configuration portable**, chargez le CSV des lieux et la configuration de codes dans l’ordre de votre choix.
2. Contrôlez la colonne **Codes rattachés**. Si les sources ne précisent plus le parent de la préproduction, le même code retrouve sa destination dans `WAPTEXT-Master.json`.
3. Cliquez sur **Exporter une copie ailleurs…** pour le JSON ou préparez le ZIP dans **Autres réglages et export ZIP**. La copie garde ce lien et le fichier actif reste intact. Pour remplacer la liste du dossier en cours, vérifiez les suppressions puis choisissez **Enregistrer dans ce dossier portable**.

Le même mécanisme fonctionne dans **`Config/WAPTEXT-Config.exe`**. Choisissez les deux sources, cliquez sur **Analyser la sélection** puis sur **Créer WAPTEXT-Master.json** ou **Exporter le ZIP**. Une nouvelle destination explicite reste prioritaire.

**Mise à jour** — Fermez la console. Extrayez la nouvelle version dans un autre dossier, gardez `WAPTEXT.portable` et copiez votre fichier maître près de `WAPTEXT.exe`. Une installation vierge ne connaît que les liens présents dans les sources. Si aucun parent n’est connu, vous pouvez l’indiquer une première fois et enregistrer dans ce dossier.

[Formats et fusion des sites](https://github.com/M4D135/WAPTEXT/blob/v3.5-6/docs/CONFIGURATION.md) · [Exemples pour Config](https://github.com/M4D135/WAPTEXT/blob/v3.5-6/Atelier/README.md)

**Les fichiers de configuration sont privés et non chiffrés.** Gardez-les hors des dépôts et des téléchargements publics.

## Fonctions de la console

- **Configuration** réunit sept écrans. [Retrouver un client installé ailleurs](docs/CONFIGURATION.md#retrouver-un-client-installé-ailleurs).
- **Postes** regroupe la recherche, les filtres et l’import de noms. Le menu se replie sans perdre la sélection. Les actions apparaissent quand des postes sont cochés.
- [Sites et carte](docs/CARTE.md) affiche les sites et les actions en premier. La carte reste disponible à la demande.
- [Codes rattachés](docs/CONFIGURATION.md#vérifier-le-site-métier) permet de regrouper des codes sous un même site et de contrôler le code du nom. Un filtre de site absent donne zéro résultat.
- [Explorateur AD](docs/ANNUAIRE.md) avec arborescence, fil d’Ariane, favoris et clavier.
- [File et journaux](docs/SUIVI-REQUETES.md) avec date et sortie du dernier audit par paquet, selon les données disponibles.
- [Requêtes WAPT](docs/SUIVI-REQUETES.md) avec catalogue de référence et assistant de préparation.

## Par où commencer

- [Guide du technicien](GUIDE.txt) et [périmètre fonctionnel](COUVERTURE.txt)
- [Préparer une configuration locale](Atelier/README.md) dans l’atelier inclus
- [Reconstituer le ZIP portable](RECONSTRUCTION.txt) ou lancer manuellement **Actions → WAPTEXT Windows x64 DEV → Run workflow**
- [Lots, panier et reprise](docs/CAMPAGNES.md) et [suivi des paquets et requêtes](docs/SUIVI-REQUETES.md)
- [Tests et limites](VALIDATION.txt), [recette Windows](docs/RECETTE-WINDOWS.md) et [matrice de parité](docs/PARITE.md)
- [Dernière étape et reprise technique](docs/REPRISE.md)
- [Reprise Codex](RELAIS-CODEX.md) avec feuille de route et critères de recette. Commencer par le chapitre 14.

## Trois parcours

1. **Explorer le parc**. Tableau de bord, requêtes, graphiques et filtres cumulables, accès direct aux fiches, inventaire WAPT en priorité. WMI direct à la demande. Les commandes de la CLI sont documentées par son aide.
2. **Préparer des lots**. Sélection sur toutes les pages, liste de paquets, pilote, vagues et suivi par poste. L’envoi et la réussite d’une installation sont des états différents. Utiliser uniquement des cibles de recette autorisées.
3. **Préparer les profils**. Créez le fichier portable depuis la console ou avec WAPTEXT Config. Pour une configuration commune sous `%ProgramData%\WAPTEXT`, suivez les [règles de priorité](docs/CONFIGURATION.md).

Après construction, depuis le répertoire de la CLI

~~~text
waptext-cli.exe --help
waptext-cli.exe --json --config
waptext-cli.exe --demo hosts.stats site
waptext-cli.exe --demo selection.audit
waptext-cli.exe --demo waves.plan 5 50 sites
waptext-cli.exe --json --bench
~~~

## Périmètre de recette

Les données de démonstration sont fictives. Les ACL, WADS, l’authentification Windows, les changements d’OU et l’administration des postes nécessitent la validation des contrats, des délégations et des effets réels sur un banc adapté. La mise en domaine est hors périmètre.

La console, la CLI et le préparateur utilisent Rust. Les vues WebView2 emploient HTML, CSS et JavaScript. Les sources conservent les adaptateurs Python et les outils de maintenance des anciennes installations. La distribution 3.5-6 fournit uniquement le ZIP portable. La CI construit et contrôle l’archive sans déploiement.

L’assistant Débloquer affiche les contrôles de file et de service. Le retrait et le rétablissement d’une dépendance restent limités à un exercice local fictif. Le moteur de suivi peut solliciter le client WAPT installé pour signer une lecture de la file si le technicien active cette option.

## Confidentialité

N’ajoutez aucun fichier de configuration réel, code de site réel, journal, capture interne, certificat personnel, ticket d’assistance ou identifiant à ce dépôt ou à la CI. Conservez les sources de configuration et leur master hors du dossier de développement. Les exemples versionnés passent par une liste explicite. Les fichiers de contrôle, le manifeste et les binaires calculés pendant une construction doivent rester dans la copie de travail de fabrication.

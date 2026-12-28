# WAPTEXT

Console de gestion de parc pour Windows x64, édition générique 3.5-3. Le moteur, le client en ligne de commande et les installateurs sont en Rust. Les vues WebView2 emploient HTML, CSS et JavaScript. Les points d’entrée de l’agent WAPT restent en Python. Aucun exécutable PowerShell n’est requis par l’application.

## Télécharger WAPTEXT 3.5-3 pour Windows x64

**[Version portable · ZIP](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-3/WAPTEXT-3.5-3-Portable-x64.zip)** · **[Setup complet · ZIP](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-3/WAPTEXT-3.5-3-Setup-x64.zip)** · [Autres fichiers et empreintes](https://github.com/M4D135/WAPTEXT/releases/tag/v3.5-3)

Pour la version portable, extrayez tout le ZIP et ouvrez `WAPTEXT.exe`. Le Setup ajoute le raccourci au menu Démarrer du compte Windows. Les deux versions utilisent Microsoft Edge WebView2 Evergreen. Les programmes sont non signés. Les paquets WAPT facultatifs restent de maturité DEV.

## Réunir les sites et la préproduction

Dans **Configuration → Configuration portable**, importez le CSV des sites et le fichier de configuration dans l’ordre de votre choix. Vérifiez la liste fusionnée, puis cliquez sur **Exporter la configuration…**. Glissez le seul fichier `WAPTEXT-Master.json` à côté de `WAPTEXT.exe` et relancez la console.

[Guide et exemple](docs/CONFIGURATION.md) · [Atelier autonome](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-3/WAPTEXT-Config-1.1.2-x64.zip) · [Dernière version publiée](https://github.com/M4D135/WAPTEXT/releases/latest)

Le fichier contient des données privées. Conservez-le hors des sources et des archives publiques.

## Fonctions de la console

- **Configuration** réunit sept écrans. [Retrouver un client installé ailleurs](docs/CONFIGURATION.md#retrouver-un-client-installé-ailleurs).
- [Carte des sites](docs/CARTE.md) avec fond local, agrandissement, déplacement et transfert vers les fiches ou un lot.
- [Explorateur AD](docs/ANNUAIRE.md) avec arborescence, fil d’Ariane, favoris et clavier.
- [File et journaux](docs/SUIVI-REQUETES.md) avec date et sortie du dernier audit par paquet, selon les données disponibles.
- Le raccourci et l’entrée des applications installées s’appellent **WAPTEXT**. Une mise à jour conserve les raccourcis personnalisés.

## Par où commencer

- [Guide du technicien](GUIDE.txt) et [périmètre fonctionnel](COUVERTURE.txt)
- [Préparer une configuration locale](Atelier/README.md) dans une application autonome
- [Reconstituer les programmes et le paquet](RECONSTRUCTION.txt) ou lancer manuellement **Actions → WAPTEXT Windows x64 DEV → Run workflow**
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

Les données de démonstration sont fictives. Les modèles de paquet et l’installation gérée possèdent une identité distincte. Aucune migration d’une distribution interne n’est présumée. Ne superposez pas l’installation individuelle à une installation antérieure dans le même dossier. Dédiez un profil Windows de test à la recette. Le paquet technicien modifie le menu d’outils externes. Le paquet d’horaires est indépendant et agit sur le service de la machine où il est installé.

Les artefacts de CI sont non signés, sans publication de version ni déploiement. La signature de code et la signature du paquet sont deux opérations distinctes du circuit de livraison interne. Les ACL, WADS, l’authentification Windows, les changements d’OU et l’administration des postes nécessitent la validation des contrats, des délégations et des effets réels sur un banc adapté. La mise en domaine est hors périmètre.

L’assistant Débloquer affiche les contrôles de file et de service. Le retrait et le rétablissement d’une dépendance restent limités à un exercice local fictif. Le moteur de suivi peut solliciter le client WAPT installé pour signer une lecture de la file si le technicien active cette option.

## Confidentialité

N’ajoutez aucun fichier de configuration réel, code de site réel, journal, capture interne, certificat personnel, ticket d’assistance ou identifiant à ce dépôt ou à la CI. Conservez les sources de configuration et leur master hors du dossier de développement. Les exemples versionnés passent par une liste explicite. Les fichiers de contrôle, le manifeste et les binaires calculés pendant une construction doivent rester dans la copie de travail de fabrication.

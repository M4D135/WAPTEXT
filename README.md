# WAPTEXT

## [⬇ Télécharger WAPTEXT 3.5-5 · ZIP portable Windows x64](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-5/WAPTEXT-3.5-5-Portable-x64.zip)

Extrayez **tout le ZIP** dans un dossier local accessible en écriture et lancez **`WAPTEXT.exe`**. La console, la ligne de commande et WAPTEXT Config sont réunies dans ce dossier. Aucun programme d’installation à lancer. Le moteur Microsoft Edge WebView2 Evergreen est requis. Les exécutables sont non signés.

[Empreinte SHA-256](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-5/SHA256.txt) · [Notes de version](https://github.com/M4D135/WAPTEXT/releases/tag/v3.5-5) · [Guide du technicien](https://github.com/M4D135/WAPTEXT/blob/v3.5-5/GUIDE.txt) · [Recette Windows](https://github.com/M4D135/WAPTEXT/blob/v3.5-5/docs/RECETTE-WINDOWS.md)

### Importer les sites et les rattachements

1. Dans **Configuration → Configuration portable**, importez le fichier de configuration dans **Codes et préproduction**. Vous pouvez ajouter le CSV des lieux avant ou après.
2. Contrôlez la colonne **Codes rattachés**. Une préproduction identifiée sous un site codé reprend automatiquement ce site. Si la destination manque, indiquez son code dans **Rattacher la préproduction au site** ou laissez la préproduction autonome.
3. Vérifiez les changements de la liste des sites puis choisissez **Enregistrer dans ce dossier portable**. Les liens font partie de `WAPTEXT-Master.json`, à côté de `WAPTEXT.exe`. Actualisez le parc pour les voir dans **Postes**.

Le dossier portable mémorise le site choisi pour un même code de préproduction lors des prochains imports. Gardez le marqueur `WAPTEXT.portable`. Pour transférer l’ensemble, fermez la console et copiez le dossier complet sur un canal privé. Pour mettre l’application à jour, extrayez la nouvelle version dans un autre dossier, puis copiez votre fichier maître près du nouvel exécutable.

Pour préparer une configuration séparée, ouvrez **`Config/WAPTEXT-Config.exe`**. Après analyse, contrôlez les codes et cliquez sur **Créer WAPTEXT-Master.json** ou **Exporter le ZIP**. L’outil relit le fichier et indique sa destination.

[Formats et fusion des sites](https://github.com/M4D135/WAPTEXT/blob/v3.5-5/docs/CONFIGURATION.md) · [Exemples pour Config](https://github.com/M4D135/WAPTEXT/blob/v3.5-5/Atelier/README.md)

**Les fichiers de configuration sont privés et non chiffrés.** Gardez-les hors des dépôts et des téléchargements publics.

### Piloter le parc

- **Postes** réunit l’inventaire, les filtres par site et les échanges de listes. La sélection suit la navigation entre les vues. [Sites et carte](https://github.com/M4D135/WAPTEXT/blob/v3.5-5/docs/CARTE.md) ouvre la liste des sites et affiche la carte à la demande.
- [Lots et vagues](https://github.com/M4D135/WAPTEXT/blob/v3.5-5/docs/CAMPAGNES.md) permet de préparer une sélection, un pilote et les vagues suivantes.
- [Suivi et requêtes](https://github.com/M4D135/WAPTEXT/blob/v3.5-5/docs/SUIVI-REQUETES.md) décrit la file, les journaux disponibles par paquet et l’assistant de requêtes WAPT.

---

## Sources de la branche principale

La branche `main` conserve le code de référence **3.4-1**. Le [code de la version portable 3.5-5](https://github.com/M4D135/WAPTEXT/tree/v3.5-5) est disponible dans son tag. Les indications suivantes concernent les sources de cette branche.

Le moteur, le client en ligne de commande et les installateurs sont en Rust. Les vues WebView2 emploient HTML, CSS et JavaScript. Les points d’entrée de l’agent WAPT restent en Python. Aucun exécutable PowerShell n’est requis par l’application.

### Documentation de la référence 3.4-1

- [Guide du technicien](GUIDE.txt) et [périmètre fonctionnel](COUVERTURE.txt)
- [Préparer une configuration locale](Atelier/README.md) dans une application autonome
- [Reconstituer les programmes et le paquet](RECONSTRUCTION.txt) ou lancer manuellement **Actions → WAPTEXT Windows x64 DEV → Run workflow**
- [Tests et limites](VALIDATION.txt)
- [Reprise Codex](RELAIS-CODEX.md) avec feuille de route et critères de recette. Commencer par le chapitre 14.

### Trois parcours

1. **Explorer le parc**. Tableau de bord, requêtes, graphiques et filtres cumulables, accès direct aux fiches, inventaire WAPT en priorité. WMI direct à la demande. Les commandes de la CLI sont documentées par son aide.
2. **Préparer des lots**. Sélection sur toutes les pages, liste de paquets, pilote, vagues et suivi par poste. L’envoi et la réussite d’une installation sont des états différents. Utiliser uniquement des cibles de recette autorisées.
3. **Préparer les profils**. WAPTEXT Config fusionne les formats pris en charge localement. Un administrateur peut distribuer le fichier facultatif WAPTEXT-Master.json dans %ProgramData%\WAPTEXT, hors de ce dépôt. La console utilise uniquement son schéma de sites et de thème et respecte les choix déjà enregistrés.

Après construction, depuis le répertoire de la CLI

~~~text
waptext-cli.exe --help
waptext-cli.exe --demo hosts.stats site
waptext-cli.exe --demo waves.plan 5 50 sites
waptext-cli.exe --json --bench
~~~

### Périmètre de recette

Les données de démonstration sont fictives. Les modèles de paquet et l’installation gérée possèdent une identité distincte. Aucune migration d’une distribution interne n’est présumée. Ne superposez pas l’installation individuelle à une installation antérieure dans le même dossier. Dédiez un profil Windows de test à la recette. Le paquet technicien modifie le menu d’outils externes. Le paquet d’horaires est indépendant et agit sur le service de la machine où il est installé.

Les artefacts de CI sont non signés, sans publication de version ni déploiement. La signature de code et la signature du paquet sont deux opérations distinctes du circuit de livraison interne. Les ACL, WADS, l’authentification Windows, les changements d’OU et l’administration des postes nécessitent la validation des contrats, des délégations et des effets réels sur un banc adapté. La mise en domaine est hors périmètre.

Chantiers/ contient des prototypes séparés de la version compilée. La réparation de dépendance en deux étapes reste à intégrer et à qualifier. Les références aux autres produits décrivent des parcours de travail et des formats compatibles. Leurs dépôts ne sont pas nécessaires à la compilation.

## Confidentialité

N’ajoutez aucun fichier de configuration réel, code de site réel, journal, capture interne, certificat personnel, ticket d’assistance ou identifiant à ce dépôt ou à la CI. Conservez les sources de configuration et leur master hors du dossier de développement. Les exemples versionnés passent par une liste explicite. Les fichiers de contrôle, le manifeste et les binaires calculés pendant une construction doivent rester dans la copie de travail de fabrication.

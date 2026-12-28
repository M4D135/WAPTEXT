# WAPTEXT

## [⬇ Télécharger WAPTEXT 3.5-1 · Setup Windows x64 (ZIP, 4,4 Mo)](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-1/WAPTEXT-3.5-1-Setup-x64.zip)

**Installation** — Décompressez le ZIP puis lancez `WAPTEXT-3.5-1-Setup-x64.exe`. Le Setup installe la console et la ligne de commande pour votre compte Windows. Le runtime Microsoft Edge WebView2 Evergreen est requis. L’installateur est non signé.

[Dernière version](https://github.com/M4D135/WAPTEXT/releases/latest) · [Empreintes SHA-256](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-1/SHA256.txt) · [Guide du technicien](https://github.com/M4D135/WAPTEXT/blob/v3.5-1/GUIDE.txt) · [Résultats des tests Windows](https://github.com/M4D135/WAPTEXT/blob/v3.5-1/docs/RECETTE-WINDOWS.md)

WAPTEXT réunit la gestion des postes, les déploiements par vagues, le suivi des files et des journaux par paquet, la carte des sites et les requêtes WAPT.

### Autres téléchargements

| Fichier | Contenu |
| --- | --- |
| [Archive complète 3.5-1 · ZIP](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-1/WAPTEXT-3.5-1-x64.zip) | Setup, console portable, CLI et 16 exemples de commandes |
| [WAPTEXT Config 1.1 · ZIP](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-1/WAPTEXT-Config-1.1-x64.zip) | Préparation des configurations locales et exemples fictifs |
| [Paquet technicien 3.5-1 · WAPT](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-1/DEMO00-WaptExternalTools_3.5-1_x64_windows_10.0_DEV.wapt) | Installation gérée de la console et intégration au menu WAPT |
| [Paquet horaires 1.1-1 · WAPT](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-1/local-waptext-horaires_1.1-1_x64_windows_10.0_DEV.wapt) | Gestion des horaires du service WAPT sur la machine cible |
| [Sources 3.5-1 · ZIP](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-1/WAPTEXT-3.5-1-sources.zip) | Code, tests et instructions de reconstruction |

Les deux paquets WAPT sont facultatifs, non signés et de maturité DEV. Réservez-les à un environnement de recette isolé. Pour l’installation personnelle, le Setup suffit.

### Utiliser WAPTEXT 3.5-1

- [Préparer un lot de paquets, organiser les vagues et reprendre une campagne](https://github.com/M4D135/WAPTEXT/blob/v3.5-1/docs/CAMPAGNES.md)
- [Consulter les files et les journaux, trouver un rapport et créer une requête](https://github.com/M4D135/WAPTEXT/blob/v3.5-1/docs/SUIVI-REQUETES.md)
- [Vérifier les fonctions disponibles et les limites de la version](https://github.com/M4D135/WAPTEXT/blob/v3.5-1/docs/PARITE.md)
- [Parcourir le code de la version publiée](https://github.com/M4D135/WAPTEXT/tree/v3.5-1) ou [reconstruire la version 3.5-1](https://github.com/M4D135/WAPTEXT/blob/v3.5-1/RECONSTRUCTION.txt)

---

## Sources de la branche principale

La branche `main` conserve le code de référence **3.4-1**. Les liens de téléchargement ci-dessus pointent vers la version publiée **3.5-1**. Les indications suivantes concernent les sources de cette branche.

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

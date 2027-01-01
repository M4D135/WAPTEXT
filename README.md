# WAPTEXT · Parc WAPT & AD

Sur cette branche expérimentale, découvrez le [bureau unifié et ses onglets](docs/BUREAU.md) et les [lectures communes à la console, au terminal et à Relais](docs/RELAIS.md). Le téléchargement ci-dessous correspond à la version publiée.

## [⬇ Télécharger WAPTEXT 3.5-30 · ZIP portable Windows x64](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-30/WAPTEXT-3.5-30-Portable-x64.zip)

Extrayez **tout le ZIP** dans un dossier local accessible en écriture et lancez **`WAPTEXT.exe`**. La console, la ligne de commande et WAPTEXT Config sont réunies dans ce dossier. Aucun programme d’installation à lancer. Le moteur Microsoft Edge WebView2 Evergreen est requis. Les exécutables sont non signés.

[Empreinte SHA-256](https://github.com/M4D135/WAPTEXT/releases/download/v3.5-30/SHA256.txt) · [Notes de version](https://github.com/M4D135/WAPTEXT/releases/tag/v3.5-30) · [Guide du technicien](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/GUIDE.txt) · [Recette Windows](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/RECETTE-WINDOWS.md)

[Relais complet pour Claude Code](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/RELAIS-CLAUDE-CODE.md) · [Code de la console](https://github.com/M4D135/WAPTEXT/tree/dev/console-3.5)

### Nouveautés de la 3.5-30

- **[Un seul écran Déploiement](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/DEPLOYER.md#un-seul-écran)** · Lots et vagues, actions à distance et suivi en trois onglets, avec un lot préparé depuis Postes.
- **[Un seul contrôle avant l’envoi](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/DEPLOYER.md#un-seul-contrôle-avant-lenvoi)** · Dépôt, dépendances, place libre, redémarrage en attente et certificat. Le dépôt est relu au moment de confirmer.
- **[Une sélection propre et un pilote](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/DEPLOYER.md#nettoyer-la-sélection)** · Postes en erreur ou douteux retirés d’un clic, un poste joignable proposé par site.
- **[Campagnes à reprendre](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/DEPLOYER.md#garder-une-campagne-et-la-reprendre)** · Gardées d’une session à l’autre, avec une règle de passage entre les vagues, des modèles et un compte rendu.
- **[Fiche d’un paquet et contrôle du dépôt](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/DEPLOYER.md#la-fiche-dun-paquet)** · Postes à jour ou en retard, dépendances absentes, signataires.
- **[Revenir à la version d’avant](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/DEPLOYER.md#revenir-à-la-version-davant)** · Poste par poste, avec relecture après chaque pas.
- **[Les échecs par cause](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/DEPLOYER.md#comprendre-un-échec)** · Tous les paquets en erreur du parc, leurs postes et votre solution notée.

**Démarrage depuis un partage réseau** · Copiez le dossier complet sur un disque local accessible en écriture. Lancez `WAPTEXT.exe` depuis cette copie. Votre éventuel `WAPTEXT-Master.json` reste privé, à côté de l’exécutable.

Sur les 47 parcours d’annuaire comparés, 43 sont couverts, 2 sont bornés par décision et 2 sont exclus. [Vérifiez les limites avant de changer d’outil](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/COUVERTURE-ANNUAIRE.md). Les essais utilisent un annuaire simulé.

### L’annuaire dans la supervision du parc

1. Dans **Annuaire → Explorateur AD → Espace local**, préparez un filtre LDAP. Ouvrez **Supervision AD**, choisissez une unité et un indicateur, puis actualisez sa mesure.
2. Dans **Parc → Supervision**, personnalisez le tableau et choisissez **Ajouter un widget**. Les mesures AD et les sondes d’inventaire enregistrées sont proposées dès le chargement du parc. **Relire les widgets AD expirés** les actualise sur demande. **AD · 5 min** reste actif jusqu’à la sortie de cette vue. Leur date et leur durée de validité permettent de repérer une mesure ancienne.
3. Pour traiter un cas, ouvrez **Procédures** dans l’espace local. Rattachez vos constats avant et après intervention à la même identité. Une procédure guide le travail sans exécuter de commande.

[Mode d’emploi de l’annuaire](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/ANNUAIRE.md#espace-local) · [Préparer une présentation](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/SUPERVISION.md) · [Couverture et limites](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/COUVERTURE-ANNUAIRE.md)

### [Plan et photo aérienne des sites](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/CARTE.md)

Dans **Parc → Sites et carte → Carte**, choisissez **Hors ligne**, **Plan IGN** ou **Photo aérienne**. La première demande en ligne requiert votre accord. L’IGN reçoit la zone arrondie du cadrage et votre adresse IP. Les codes, les libellés, les effectifs et les identifiants restent sur le poste. Si le fond ne charge pas, le tracé local reste utilisable.

Sur un écran très large, la liste, la carte et la fiche du site s’affichent ensemble. **Tableau de bord**, **Postes** et **Supervision** utilisent aussi la largeur disponible. L’alerte sur les UUID indique une seule fois combien de fiches sont concernées.

**Aucun point visible ?** Cliquez sur **Carte** pour distinguer un filtre actif d’un référentiel vide ou sans coordonnées. Si vous avez changé de dossier, vérifiez que votre fichier privé `WAPTEXT-Master.json` accompagne le nouvel exécutable. Conservez une copie de votre fichier avant toute modification.

### Connexion Windows avec WAPT 2.7

Dans **Connexion WAPT**, choisissez **Session Windows** puis **Se connecter**. Avec WAPT Enterprise 2.7.0.19718, le serveur peut accepter la connexion Kerberos et demander ensuite un certificat client. Si la lecture du compte est refusée pour cette raison, la 3.5-30 demande automatiquement un certificat temporaire au nom confirmé par WAPT. Le SSO conserve le compte Windows courant sans nouvelle saisie.

Pour mettre à jour le portable, fermez WAPTEXT et extrayez le ZIP complet dans un nouveau dossier. Si vous avez un fichier privé `WAPTEXT-Master.json`, copiez-le à côté du nouvel exécutable. Conservez l’ancien dossier jusqu’à la vérification de votre inventaire.

[Contrôles du SSO et limites](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/CONFIGURATION.md#connexion-windows-avec-wapt-27) · Les écritures directes des droits WAPT et des attentes WADS restent verrouillées sur cette version du serveur.

### Fonctions de l’annuaire

- **Retrouver un objet** par son nom distinctif complet, GUID ou SID. Conservez plusieurs vues de colonnes par type de résultat et restaurez la dernière vue supprimée.
- **Recenser une branche** unité par unité, reprendre une lecture interrompue et repérer les lacunes avant de classer la copie hors connexion.
- **Sauvegarder l’espace local** dans **Entretien**. Les copies protégées dépendent du profil Windows, du compte et du périmètre. Elles restent séparées du fichier maître portable.
- **Préparer une intervention** dans [Explorateur AD](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/ANNUAIRE.md). Sélectionnez jusqu’à 100 identités et préparez des réactivations, déverrouillages, désactivations, échéances ou changements obligatoires. Chaque compte a son aperçu et sa confirmation.
- **Corriger une fiche** avec comparaison avant écriture. Gérez la date de fin de compte, la désactivation, le changement de mot de passe obligatoire et le déplacement d’un utilisateur. Créez une unité ou annulez sa création récente sous conditions.
- **Expliquer un accès** avec les groupes imbriqués. Consultez les indices de délégation, la stratégie disponible et les verrouillages récents. L’assistant construit des filtres LDAP réutilisables.
- **Conserver les relevés** dans un espace local protégé sous Windows. Comparez les copies, rapprochez les affectations déclarées des observations WAPT et préparez un compte rendu.
- **Exporter un bilan AD** sur deux diapositives en HTML, PDF ou PowerPoint à partir des résultats filtrés. Les compteurs excluent les noms et identifiants.

[Consulter les 47 parcours et leurs limites](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/COUVERTURE-ANNUAIRE.md). Les écritures ont été testées sur des réponses simulées. Vérifiez les délégations dans un domaine de recette avant de retirer vos outils actuels.

### [Parc WAPT & AD](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/ANNUAIRE.md)

Dans **Postes**, cliquez sur le nom d’un utilisateur pour voir les comptes signalés par WAPT et le dernier compte connu. **Lire le relevé WMI** consulte l’inventaire conservé sur le serveur. Si les sources divergent, la fiche le signale. **Voir les observations** retrouve les postes concernés. **Rechercher dans l’annuaire** prépare la recherche du compte choisi.

Dans l’explorateur AD, filtrez les comptes verrouillés, les mots de passe expirés ou les comptes qui arrivent à échéance. Ouvrez deux fiches du même type pour comparer leurs groupes directs. Le suivi des opérations distingue un résultat vérifié, un échec et une réponse à contrôler.

Dans la fiche du poste, **Intervenir → Préparer ce poste** ouvre son brouillon de renommage. Pour plusieurs postes, ouvrez **Annuaire → Renommage → Par lot** et collez un nom par ligne. Vérifiez les absents, les doublons et les propositions avant d’ajouter les fiches prêtes au lot. Chaque changement reste soumis à une vérification individuelle et à une confirmation.

### Choisir les outils et vérifier les droits

Ouvrez **Configuration → Réglages et transferts → Fonctionnalités**. Les cases permettent de choisir les vues et les actions. Vous pouvez, par exemple, conserver les audits et les journaux tout en désactivant la désinstallation. Cliquez sur **Appliquer**. Les réglages suivent le dossier portable. **Tout activé** reste accessible. [Détail des interrupteurs](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/CONFIGURATION.md#choisir-les-fonctionnalités)

Dans **Configuration → Comptes**, vérifiez les privilèges de la session Windows, les profils dédiés et les droits déclarés par WAPT. Les droits inconnus restent signalés. Les confirmations sensibles demandent une vérification explicite. Pour un envoi à distance, saisissez le nombre de cibles, même pour un poste.

### Rapports et widgets

Dans **Tableau de bord**, cliquez sur **Hors ligne** ou **À vérifier**. Si un seul poste correspond, **Ouvrir la fiche** mène directement à ce poste. Dans **Supervision**, la loupe agrandit un widget. Recherchez une valeur, puis cliquez sur une ligne avec une flèche pour retrouver les postes concernés. Le bouton des seuils atteints passe d’une alerte à la suivante.

**Renommage** réunit **Un poste**, **Par lot** et **Rangement OU**. **Agent WAPT → Maintenance** réunit le service, le cache et les journaux. Utilisez **Ctrl + K** pour retrouver un outil et **Alt + ←** pour revenir à la vue précédente. La recherche rapide retrouve aussi les vues récentes de la session. Les jauges indiquent les proportions du relevé. Survolez la légende ou parcourez-la au clavier pour repérer une catégorie sur le graphique. Vous pouvez couper les animations dans la console ou dans Windows.

Après la connexion WAPT, **Analyse du parc → Requêtes serveur → Rapport** et **Tableau de bord → Ajouter un widget** affichent les titres disponibles pour votre compte. Cherchez un nom ou tapez `#24` dans le catalogue des widgets pour viser le numéro 24. Cette lecture ne lance aucun rapport. [Utiliser les rapports dans Supervision](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/SUPERVISION.md#choisir-les-sources-et-actualiser-les-chiffres)

### Dépannage des comptes

Dans **Annuaire → Explorateur AD**, ouvrez le nom puis **Lire la fiche et les groupes**. Si les conditions sont réunies, vous pouvez réactiver un compte utilisateur ou ordinateur et déverrouiller un compte utilisateur. Contrôlez le compte et son emplacement avant de confirmer. [Actions, droits et limites](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/ANNUAIRE.md#dépanner-un-compte)

### [Sites et lieux](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/CONFIGURATION.md#vérifier-le-site-métier)

Dans **Configuration → Sites et codes → Sites et lieux**, ouvrez **Modifier** sur le lieu de destination. Renseignez **Code site** et les **Codes rattachés à ce site**, puis vérifiez l’aperçu. Dès la confirmation, les effectifs et la liste des postes sans coordonnées tiennent compte de la nouvelle règle sur le relevé courant. Aucun code service à saisir.

- Si la préproduction est détectée sans destination ni coordonnées, contrôlez **Site de destination** puis cliquez sur **Vérifier le rattachement** et confirmez. La ligne de préproduction indique le site qui compte les postes et ses coordonnées.
- Cliquez sur un en-tête pour trier les lieux. Un second clic inverse l’ordre.
- Dans **Modifier**, choisissez **Dupliquer** pour reprendre la commune et les coordonnées, ou **Supprimer** pour examiner les conséquences avant de confirmer. La suppression concerne uniquement la fiche du lieu.
- Pour rechercher une adresse publique, ouvrez **Chercher sur Google Maps**. Seul le texte saisi dans la recherche est transmis à Google à votre demande. Copiez le couple latitude et longitude depuis la carte et collez-le dans la fiche.

### [Supervision et présentations](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/SUPERVISION.md)

**Pour essayer sans serveur**, ouvrez **Parc → Supervision → Essayer la démonstration**, puis **Présenter**. La console propose des diapositives à partir de 2 844 postes fictifs. L’essai laisse votre configuration intacte.

- **Suivre le parc**. Partez d’un modèle ou créez un tableau vide. Réglez les filtres et les seuils de chaque widget. Sur un inventaire connecté, cliquez sur une catégorie pour ouvrir les postes correspondants.
- **Préparer une réunion**. Réorganisez les diapositives 16:9 à la souris ou au clavier. Projetez ou exportez en PowerPoint, PDF, HTML, Excel ou CSV. La présentation garde les chiffres affichés à l’ouverture de l’éditeur.
- **Réutiliser le tableau**. Enregistrez la disposition dans le fichier portable. Les chiffres seront recalculés pour le compte connecté. Gardez les bilans exportés dans un emplacement privé.

### Retrouver les codes des sites dans Active Directory

1. Sur un poste du domaine, ouvrez **Configuration → Sites et codes → Configuration portable**. Importez **Sites et communes** et **Codes et préproduction** dans l’ordre de votre choix.
2. Si la configuration indique les branches de sites, WAPTEXT lit leurs unités d’organisation (OU) enfants directes avec votre session Windows. Vérifiez le nombre d’OU lues et **Codes des lieux**. **Relire les OU** relance la recherche. Pour travailler hors ligne, choisissez **Fichiers seuls** avant l’import.
3. Vérifiez **Codes rattachés** pour la préproduction, puis cliquez sur **Enregistrer dans ce dossier portable**. Les lieux, les codes, les services et les rattachements restent dans `WAPTEXT-Master.json` à côté de l’exécutable. Les réglages validés sont ensuite enregistrés automatiquement.

Les codes déclarés et les règles de la configuration sont prioritaires. À défaut, WAPTEXT lit le suffixe de l’OU de site, deux lettres par défaut. Les initiales du lieu dans le CSV ne servent jamais à coder un site ordinaire. Dans WAPTEXT Config, cliquez sur **sans code** pour retrouver les lieux à vérifier.

Pour créer une copie, choisissez **Exporter une copie ailleurs…** ou ouvrez **Autres réglages et export ZIP**. Vous pouvez aussi lancer **`Config/WAPTEXT-Config.exe`**, choisir les deux fichiers, cliquer sur **Analyser la sélection** puis sur **Créer WAPTEXT-Master.json** ou **Exporter le ZIP**. Les copies conservent le rattachement sans changer le dossier actif.

[Formats et fusion des sites](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/docs/CONFIGURATION.md) · [Exemples pour Config](https://github.com/M4D135/WAPTEXT/blob/v3.5-30/Atelier/README.md)

**Les fichiers de configuration sont privés et non chiffrés.** Gardez-les hors des dépôts et des téléchargements publics.

### Vérifier la configuration et ouvrir un guide

Dans **Tableau de bord → État de WAPTEXT**, repérez les lignes à vérifier. **Corriger** ouvre le réglage concerné. Dans **Configuration → Réglages et transferts**, [comparez les préréglages](docs/CONFIGURATION.md#choisir-les-fonctionnalités) ou [ajustez les seuils du parc](docs/CONFIGURATION.md#régler-les-seuils-du-parc) avec un aperçu des effectifs.

Après extraction du ZIP entier, **Ctrl + K → Ouvrir le guide** propose l’aide de l’écran et les autres guides. Ils s’ouvrent dans le navigateur, sans connexion Internet.

### Contrôler le serveur et relire ses droits

Dans **Serveur WAPT → Serveur**, vérifiez [les sept contrôles à la demande](docs/CONFIGURATION.md#contrôler-le-serveur-wapt). **Relire mes droits déclarés** actualise le bilan du compte. En cas de refus, [retrouvez les opérations concernées](docs/SUIVI-REQUETES.md#comprendre-un-refus-du-serveur) sans les exécuter. Sur WAPT 2.7, la consultation des comptes et des rôles reste en lecture seule. Les écritures des droits et de WADS attendent une recette sur un serveur 2.7 de test.

## Fonctions de la console

- **Configuration** réunit sept écrans sous cinq entrées. [Sites et codes](docs/CONFIGURATION.md#contrôler-les-sites-et-les-codes) regroupe les lieux, la configuration portable et les règles de l’entreprise. [Retrouver un client installé ailleurs](docs/CONFIGURATION.md#retrouver-un-client-installé-ailleurs).
- [Postes](docs/POSTES.md) réunit la recherche, les vues enregistrées, l’aperçu et l’import de noms. Le menu se replie sans perdre la sélection. Les actions apparaissent quand des postes sont cochés.
- [Sites et carte](docs/CARTE.md) affiche les sites et les actions en premier. La carte reste disponible à la demande.
- [Codes rattachés](docs/CONFIGURATION.md#vérifier-le-site-métier) permet de regrouper des codes sous un même site et de contrôler le code du nom. Un filtre de site absent donne zéro résultat.
- [Explorateur AD](docs/ANNUAIRE.md) avec arborescence, recherche, comparaison de groupes et dépannage ciblé des comptes.
- [File et journaux](docs/SUIVI-REQUETES.md) avec date et sortie du dernier audit par paquet, selon les données disponibles.
- [Analyse du parc → Requêtes serveur](docs/SUIVI-REQUETES.md) avec catalogue de référence et assistant de préparation.
- [Suivre le parc et préparer une réunion](docs/SUIVRE-ET-PRESENTER.md) avec les changements depuis hier, les règles de conformité et le contrôle avant projection.

## Par où commencer

- [Guide du technicien](GUIDE.txt) et [périmètre fonctionnel](COUVERTURE.txt)
- [Préparer une configuration locale](Atelier/README.md) dans l’atelier inclus
- [Reconstituer le ZIP portable](RECONSTRUCTION.txt) ou lancer manuellement **Actions → WAPTEXT Windows x64 DEV → Run workflow**
- [L’annuaire au quotidien](docs/ANNUAIRE-AU-QUOTIDIEN.md), de l’arrivée d’une personne à la corbeille
- [Déployer sans surprise](docs/DEPLOYER.md), du choix des postes au compte rendu
- [Lots, panier et reprise](docs/CAMPAGNES.md) et [suivi des paquets et requêtes](docs/SUIVI-REQUETES.md)
- [Tests et limites](VALIDATION.txt), [recette Windows](docs/RECETTE-WINDOWS.md) et [matrice de parité](docs/PARITE.md)
- [Dernière étape et reprise technique](docs/REPRISE.md)
- [Reprise Codex](RELAIS-CODEX.md) avec feuille de route et critères de recette. Commencer par le chapitre 14.

## Trois parcours

1. **Explorer le parc**. Tableau de bord, requêtes, graphiques et filtres cumulables, accès direct aux fiches, inventaire WAPT en priorité. WMI direct à la demande. Les commandes de la CLI sont documentées par son aide et dans [Ligne de commande et console](docs/LIGNE-DE-COMMANDE.md).
2. **Préparer des lots**. Sélection sur toutes les pages, liste de paquets, pilote, vagues et suivi par poste. L’envoi et la réussite d’une installation sont des états différents. Utiliser uniquement des cibles de recette autorisées.
3. **Préparer les profils**. Créez le fichier portable depuis la console ou avec WAPTEXT Config. Pour une configuration commune sous `%ProgramData%\WAPTEXT`, suivez les [règles de priorité](docs/CONFIGURATION.md).

Après construction, depuis le répertoire de la CLI

~~~text
waptext-cli.exe --help
waptext-cli.exe --json --config
waptext-cli.exe --demo hosts.stats site
waptext-cli.exe --demo selection.audit
waptext-cli.exe --demo waves.plan 5 50 sites
waptext-cli.exe --demo --csv hosts.silent 30
waptext-cli.exe --check
waptext-cli.exe --json --bench
~~~

## Périmètre de recette

Les données de démonstration sont fictives. Les ACL, WADS, l’authentification Windows, les changements d’OU et l’administration des postes nécessitent la validation des contrats, des délégations et des effets réels sur un banc adapté. La mise en domaine est hors périmètre.

La console, la CLI et le préparateur utilisent Rust. Les vues WebView2 emploient HTML, CSS et JavaScript. Les sources conservent les adaptateurs Python et les outils de maintenance des anciennes installations. La distribution 3.5-30 fournit uniquement le ZIP portable. La CI construit et contrôle l’archive sans déploiement.

L’assistant Débloquer affiche les contrôles de file et de service. Le retrait et le rétablissement d’une dépendance restent limités à un exercice local fictif. Le moteur de suivi peut solliciter le client WAPT installé pour signer une lecture de la file si le technicien active cette option.

## Confidentialité

N’ajoutez aucun fichier de configuration réel, code de site réel, journal, capture interne, certificat personnel, ticket d’assistance ou identifiant à ce dépôt ou à la CI. Conservez les sources de configuration et leur master hors du dossier de développement. Les exemples versionnés passent par une liste explicite. Les fichiers de contrôle, le manifeste et les binaires calculés pendant une construction doivent rester dans la copie de travail de fabrication.

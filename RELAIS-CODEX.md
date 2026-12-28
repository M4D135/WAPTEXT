# WAPTEXT • Relais de développement pour Codex
> Actualisation du 28 décembre 2026 pour la série 3.5. Après lecture intégrale de ce relais historique, consulter [le dernier état de reprise](docs/REPRISE.md). Les tournées sont réservées à GLPI Pilot. La carte WAPTEXT sert à retrouver les postes et à préparer les lots. Le menu est intégré à Rust/interface et les réglages privés restent externes.

## Point de départ du 28 décembre 2026 • 3.4-1 • Windows x64

Tu reprends le développement réel de WAPTEXT. Tu peux lire ce document en tant qu’agent principal sur le Mac ou le PC Windows. L’utilisateur prévoit de mettre à ta disposition son KBZA et un PC Windows pour le banc. Vérifie leur disponibilité effective. Lis les instructions du projet et l’intégralité de ce document, puis passe à l’exécution. Réponds en français. Préviens brièvement des découvertes utiles. Évite les demandes de confirmation pour les opérations de développement locales réversibles.

L’objectif est une console d’exploitation de parc centrée sur WAPT, capable de reprendre les bons usages de Domenia, Pesto, GLPI Pilot et des anciens outils WAPTEXT. Elle doit convenir à plusieurs entreprises. Le technicien doit pouvoir préparer une intervention sur une machine ou sur plusieurs milliers de postes sans multiplier les fenêtres et les exports. Il utilise souvent des lots de paquets. La sélection, le filtrage, la préparation des cibles et le suivi de chaque machine priment sur les effets de présentation. Le produit doit garder son identité visuelle et son ergonomie clavier.

Commence par conserver une version qui fonctionne. Ne supprime aucune fonctionnalité utile sans demande explicite. La mise en domaine est exclue du projet, y compris les raccourcis vers une jonction, une sortie de domaine ou un retrait Entra. Le nommage et le déplacement concernent les ordinateurs déjà membres. Distingue clairement l’installation d’un paquet, une intervention Windows, un changement d’OU et l’installation d’un système par WADS.

### Repères pour cette session

Priorité de reprise mise à jour en fin de document. Lis immédiatement le chapitre 14 puis la recette Windows du chapitre 12. Commence en local, avec les exemples fournis. Le banc n’autorise aucune action sur un parc réel.

## 1. Première heure de reprise

1. Repère la racine contenant Rust/Cargo.toml, Atelier/, Tests/, Exemples/, DEMO00-WaptExternalTools/, README.md et .github/workflows/windows.yml. Le dépôt ne contient pas les binaires. Avant de lancer les commandes du chapitre 5, suis RECONSTRUCTION.txt pour fabriquer les éléments manquants dans une copie de travail.
2. Lis d’abord COUVERTURE.txt, puis GUIDE.txt, VALIDATION.txt et RECONSTRUCTION.txt. Vérifie le répertoire courant, les instructions AGENTS.md applicables, le statut Git, les changements locaux, les branches, les remotes et le dernier commit si le projet est déjà versionné. Si l’archive est plus ancienne que le travail local, compare les deux sans recouvrir les fichiers locaux. Travaille dans une copie ou une branche privée dédiée. Ne publie rien ni ne pousse sur main ou master sans demande de l’utilisateur.
3. Vérifie les empreintes des fichiers reçus quand elles sont fournies. Préserve l’extraction intacte comme témoin. Recherche les versions de Rust, Cargo, MSVC, du Windows SDK, de WebView2, de Node, Playwright et Python disponibles. Note la version des outils WAPT sans imprimer le contenu des INI. Identifie si le PC de banc est un vrai poste de travail, un bac à sable ou une VM restaurable. La présence d’un compte admin ne donne pas une autorisation de déploiement.
4. Si KBZA est disponible, travaille depuis la racine stable du projet. Tente la fiche privée de reprise avant de recréer une mémoire. Récupère les seuls éléments utiles aux projets. Inspecte les références privées en lecture seule. Détecte le code réellement installé avant toute hypothèse.
5. Rejoue la référence actuelle sans retoucher les résultats attendus. Distingue une dépendance absente, une erreur de construction et une régression. Commence la recette avec les 2 844 postes synthétiques. Ne dépends pas du réseau interne pour les premiers tests.
6. Rédige une courte carte des écarts dans docs/PARITE.md et un premier compte rendu dans docs/RECETTE-WINDOWS.md. Chaque ligne doit relier le besoin, l’implémentation, le test, le résultat et la prochaine action. Marque distinctement simulé, compilé, vérifié sous Windows, vérifié sur serveur de recette, partiel et absent. Aucun pourcentage sans dénominateur explicite.
7. Passe immédiatement au premier défaut bloquant reproductible puis au parcours de lot décrit au chapitre 6. Livre du code et des tests à chaque étape. Un plan, une série de maquettes ou une longue liste d’idées ne suffisent pas.

Le banc Windows sert aux essais locaux. Réserve toute modification d’un annuaire, d’un serveur, de droits, d’un poste, d’un agent ou d’un dépôt aux cibles de recette identifiées et autorisées. Si un accès manque, continue les autres tâches. Aucun contenu provenant du banc réel ne doit sortir du périmètre privé.

## 2. KBZA et continuité entre les machines

Si KBZA est installé, utilise son aide pour confirmer les commandes disponibles. Avec son mode local, essaie les commandes suivantes sans inventer une connexion.

~~~text
kbza --help
kbza reprise --help
kbza reprise show
kbza ask --offline --json --preview "WAPTEXT, contrôles de sélection et reprise d’un lot interrompu"
kbza ask --offline --json --preview "Domenia, tableaux de bord, transferts, contrôles et reçus durables"
kbza ask --offline --json --preview "Pesto, renommage et déplacement sans jonction, reprise des opérations partielles"
kbza ask --offline --json --preview "GLPI Pilot, référentiel des lieux, alias, carte et tournées"
~~~

Un aperçu peut contenir des notes privées. N’imprime pas les résultats complets dans la conversation, les logs de test ou la documentation. Vérifie la pertinence des passages en ouvrant les fichiers du projet. La mémoire sert à retrouver les sources et les décisions. Le code et les contrats de la version examinée restent la référence. Un résultat vide ne signifie pas que la fonctionnalité n’existe pas.

Conserve le mode local ou hors ligne pour les données professionnelles. Ne transfère à aucun modèle distant des inventaires, exports, identités, noms d’hôtes, informations de ticket ou configurations privées. Ne lance ni installation ni reconfiguration de KBZA dans le cadre de cette tâche. Une intégration facultative de documentation peut être proposée plus tard, sans dépendance de WAPTEXT à une IA.

Après un jalon, écris docs/REPRISE.md avec version, commit ou empreinte, tests réussis, échecs reproductibles, changements non livrés et prochaine action précise. Si la fonctionnalité existe et que la fiche courante appartient bien à ce projet, enregistre uniquement cette synthèse épurée dans l’espace de travail privé.

~~~text
kbza reprise save --goal "WAPTEXT, fiabiliser les déploiements par vagues" --next "Rejouer les tests des sélections et vérifier les reçus du pilote fictif" --source docs/REPRISE.md
~~~

Adapte les deux textes au vrai jalon. Ne remplace pas une fiche d’un autre chantier. Ne présume pas que la fiche du Mac se synchronise sur le PC. Utilise le fichier de suivi et l’empreinte du paquet pour comparer ce que chacun teste. Ne duplique pas de secrets dans la fiche.

## 3. État de départ et architecture dont tu hérites

Version de distribution 3.4-1, crate waptext 3.4.1. La construction contrôlée ici est une compilation croisée depuis Linux vers Windows x64 GNU. Relis le bilan joint pour les chiffres exacts. L’exécution de la version Windows sur le banc reste à établir. Les données artificielles et les tests Playwright sont nécessaires et insuffisants à eux seuls pour valider Kerberos, l’annuaire et WAPT Enterprise.

- Rust/src/lib.rs regroupe le moteur, le routage fermé, la liste TOOLS, les arguments du lanceur et les états de session. Rust/src/main.rs lance l’interface. Rust/src/bin/waptext-cli.rs appelle le même moteur de console. La CLI a son propre sous-système console Windows. Ne redirige pas le texte de la console vers une commande système.
- Rust/src/window.rs héberge la WebView2 et son pont. Rust/src/controller.rs coordonne le contrôleur du technicien, les profils et les plans. Rust/src/admin.rs contient la session WAPT, l’identité et la révision du parc. Rust/src/http.rs, transport.rs et profile.rs couvrent le transport, les actions admises et le profil. Ne change jamais une URL, une CA ou une identité à partir d’une valeur provenant d’un rapport.
- Rust/src/queries.rs et queries/ lisent les projections WAPT autorisées. Garder la visibilité par UUID et la distinction entre nom court, DNS complet, identifiant du rapport et identifiant de l’application logicielle. Préserver les avertissements lorsque le nombre de fiches chute.
- Rust/src/command_lang.rs analyse la saisie. commands.rs est le registre commun. terminal.rs gère les modes local, démonstration et SSO ainsi que les résultats JSON. waves.rs prépare les groupes en mémoire. deploy.rs vérifie les capacités, les identités et les réponses du client de déploiement.
- Rust/src/acl.rs, permissions.rs, imaging.rs et wads.rs couvrent les périmètres WAPT validés par le code. Respecter les limitations de version et de droits. Rust/src/workshop.rs s’occupe de la construction, de la signature et de l’envoi selon les contrôles existants.
- Rust/src/enterprise.rs et sites.rs portent l’identité d’organisation et la résolution du site. Rust/src/studio.rs et studio/ contiennent le rendu natif des nouveaux écrans, la carte, les lieux, la fusion des sites, l’analyse et le journal. Rust/src/prefs.rs et settings.rs gèrent les préférences et la portabilité.
- Rust/src/domenia.rs, domenia/, directory.rs et directory/ contiennent l’explorateur d’annuaire, les lectures et la préparation des mutations ciblées. Rust/src/pesto_work.rs et pesto_work/ pilotent l’atelier de lots. Rust/src/ops.rs et ops/ portent les diagnostics Windows. Inspecte les noms de fichiers avant de modifier.
- Rust/interface/index.html et les 23 fichiers JavaScript sont les sources de l’interface. Le HTML sous DEMO00-WaptExternalTools/pack/WAPTEXT/Web/ est généré. Ne corrige jamais uniquement la copie assemblée. Le code de l’onglet Console et du panneau de vagues se trouve dans le modèle HTML. Le fichier interface/console.js contient notamment la gestion des widgets. La liste et la sélection sont dans postes.js, les actions dans pilotage.js, les filtres visuels dans panorama.js.
- Rust/src/bin/assembler.rs et distribution.rs vérifient la cohérence du produit. Rust/src/manager.rs, managed.rs, menu.rs, rollout.rs, install.rs et bin/installer.rs couvrent les deux installations et le menu historique. DEMO00-WaptExternalTools/setup.py assure le cycle de vie du paquet technicien. Le second paquet de développement est détaillé au chapitre 8.
- Le moteur et les exécutables sont en Rust. Le produit entier n’est pas encore 100 % Rust. Il n’y a pas de PowerShell nécessaire au fonctionnement de cette livraison. Le pont, la présentation HTML/CSS/JavaScript et l’adaptateur WAPT existent encore. Distingue le code applicatif, les tests, les bibliothèques et les contraintes de l’hôte WAPT.

L’édition générique est un paquet de développement distinct. Pour un déploiement interne, définir le préfixe, la marque, le chemin, la migration des identifiants de paquet et les réglages dans le circuit privé de fabrication.

## 4. Comparaisons fonctionnelles locales

Si des projets de référence sont présents sur la machine autorisée, commence par leur documentation. Compare les parcours et les comportements. N’importe pas une archive binaire dans Git. Ne reproduis aucune donnée réelle dans une recette ou une capture. Préserve les dépôts de référence.

- Domenia fournit les références pour les widgets, le profil, les thèmes, les contrôles d’annuaire, la pagination, les opérations et les reçus durables. Vérifier les schémas des exports de préférences.
- Pesto sert pour le nommage, les contrôles de collision, les propositions par site et les déplacements. La mise en domaine est exclue.
- GLPI Pilot sert pour les cartes, tournées, villes, alias et règles de rapprochement. Le référentiel livré est synthétique.
- Les anciens outils WAPTEXT servent à vérifier le partage C$, le ping, le service de l’agent, les journaux, les listes et le passage de la machine sélectionnée entre les écrans. Ne pas importer les anciens secrets.

## 5. Contrôle du point de départ sur le banc

Dans une invite développeur Windows x64, utilise une copie de travail. D’abord construire les éléments absents du dépôt selon RECONSTRUCTION.txt. Une fois la distribution assemblée, se placer dans Rust/ et vérifier les commandes suivantes.

~~~text
rustc -Vv
cargo -V
cargo run --locked --bin assembler
cargo run --locked --bin distribution -- --verifier
cargo test --locked
cargo check --locked --all-targets
cargo run --locked --bin waptext-cli -- --demo hosts.stats site
cargo run --locked --bin waptext-cli -- --demo --json waves.plan 5 50 sites
python ../Tests/test-paquet.py
~~~

Exécute ensuite chaque fichier Tests/test-*.js avec Node et Playwright dans un répertoire de développement équipé. CHROME peut désigner Chromium. WX_SCREENS désigne le répertoire de captures factices. Sous Linux, les contrôles HTTPS simulés utilisent Python 3 et cryptography. Certaines suites Rust sont conditionnelles à la plateforme. Compare le détail, pas seulement la somme. Pour les deux jeux de données statiques, suis les instructions de RECONSTRUCTION.txt. N’utilise pas d’identifiants réels pour fabriquer un jeu de tests.

Ordre de fabrication après modification du programme

1. Si le composant de planification change, reconstruire le crate distinct Rust/horaires en premier. Suivre RECONSTRUCTION.txt pour copier son exécutable dans le modèle de paquet et vérifier sa présence avant de compiler le noyau. Réassembler l’interface par assembler --ecrire puis vérifier de nouveau avec assembler sans argument.
2. Compiler les deux programmes waptext et waptext-cli en release, les copier sous leurs noms de distribution dans le payload et effectuer la signature de code uniquement si elle est demandée et disponible dans l’environnement habilité.
3. Actualiser le manifeste avec distribution --manifest. Compiler le gestionnaire, le placer dans le payload et le signer selon la procédure autorisée. Passer distribution --finaliser puis --verifier. Une modification ultérieure impose de reprendre les étapes affectées.
4. Avec WAPTEXT_PAYLOAD pointant sur le dossier complet de neuf fichiers, compiler installer. Ne pas redistribuer un installateur construit sans contenu. Vider la variable ensuite. Produire un ZIP classique, le paquet WAPT et les sources accompagnées des validations. Vérifier la lisibilité et l’identité des fichiers après extraction.
5. La signature WAPT n’est pas la signature de code Windows. Le calcul d’une empreinte ne remplace ni l’une ni l’autre. Ne signe, ne publie et ne déploie pas sans autorisation et sans le circuit prévu par l’organisation.

## 6. Priorité utilisateur • déployer souvent, par lots, avec un périmètre lisible

Le cas principal est un technicien qui prépare une sélection de plusieurs milliers de postes, cible une application, démarre par quelques postes puis avance sans perdre sa sélection. Ouvre l’application en petit écran, sans souris, et reproduis ce parcours avec le jeu artificiel. Mesure les difficultés. Optimise les gestes avant de multiplier les écrans. La campagne et le lot doivent rester compréhensibles quand le serveur change de réponse entre deux clics.

### Ce que la version de départ fournit

Dans Postes, la case d’en-tête et la sélection de tous les résultats n’ont pas la même portée. Tous les résultats inclut les autres pages. Conserve les compteurs du filtre et de la sélection, la sélection par plage avec Maj, les opérations de soustraction, inversion dans le filtre, restriction au filtre, conservation des joignables et annulation de la dernière modification. Une sélection masquée doit être révélée ou réduite explicitement avant l’envoi. Un clic droit sur une ligne ne remplace jamais silencieusement les autres postes cochés.

Dans Lots et sélections, tester la préparation par Rust/src/waves.rs. Le pilote accepte 0 à 50 postes, la taille d’une vague de 1 à 1 000 postes. Aucun de ces réglages n’est un plafond du parc. Trois distributions sont disponibles, dans l’ordre du tableau, équilibrée entre sites et séparée par site. La révision WAPT doit encore être celle du tableau. Les identités écartées et les postes hors ligne sont distingués. Garder la possibilité de reprendre la sélection de départ. Après avoir coché une vague, Déployer prépare l’opération. Il n’existe pas d’enchaînement automatique des vagues.

La vue Actions à distance garde une liste consultable des versions. Le lanceur permet de filtrer par mots repérés dans le catalogue et d’épingler des noms en session. Une étiquette « Scripts » n’est pas une preuve du contenu. L’agent reçoit une action WAPT sur un nom de paquet approuvé. Le processus existant traite un nom de paquet à la fois. Ne prétends pas avoir imposé une version d’archive au client si le protocole n’accepte que le nom. Le premier échec ou état incertain doit arrêter les envois suivants et laisser l’historique consultable. Ne confonds jamais un accusé de demande et la réussite d’une installation.

### Prochaine livraison à coder et vérifier

1. Crée un modèle de sélection commun à Postes, Analyse, Carte, Tableau de bord, Requêtes, interventions et Actions à distance. Une vue ouvre un périmètre, elle ne coche pas ces machines à l’insu de l’opérateur. Affiche « 2 844 au total • 383 dans la vue • 120 cochés dont 3 masqués • 84 éligibles ». Les nombres sont des exemples. Un clic sur chaque nombre ouvre exactement la liste correspondante.
2. Distingue la sélection dynamique fondée sur une requête et l’instantané figé de la campagne. Associe la sélection au serveur, à l’utilisateur, au périmètre, à une révision et à une date. Clé canonique par serveur et UUID, FQDN et nom en témoins secondaires. N’associe jamais deux UUID à un nom court quand le domaine manque. Ne cible jamais une adresse IP remontée dans un rapport. Signale les contradictions et exige une nouvelle lecture.
3. Ajoute les ensembles nommés. Propose « Remplacer », « Ajouter », « Retirer », « Garder en commun », « Inverser les résultats visibles » et « Restaurer ». Montre la variation avant d’appliquer, gère une annulation de plusieurs niveaux et les groupes vides. Les exclusions temporaires doivent rester visibles tant que la campagne est ouverte. Prévois une date de validité.
4. Filtrage par clic droit sur chaque en-tête, recherche des valeurs sur toutes les pages, expression personnalisée, exclusion, vide et non vide, tri naturel, colonnes visibles, largeur et ordre. Tester PC*, *SITE*, *001, PC??, accents, espaces, valeurs manquantes, date française, versions 2.6.10 et 2.6.9, IP multiples, noms et FQDN. Les caractères de l’utilisateur restent des données. Évite les expressions régulières libres coûteuses. Conserve une barre de critères amovibles, une réinitialisation en un geste et les groupes ET ou OU.
5. Conçois un panier ordonné de paquets. Résous nom, architecture, maturité, version publiée, dépendances et conflits uniquement avec les informations garanties par le serveur. Rends visibles les paquets déjà conformes, indisponibles ou incompatibles et les conflits de dépendances. Les informations inconnues restent inconnues. Refuse les combinaisons contradictoires. Si la version ne peut être imposée, affiche la version pressentie et demande une nouvelle préparation après un changement du dépôt.
6. Implémente un aperçu unique du nombre de machines, du nombre de demandes et de leur ordre. Affiche un exemple par site, les exceptions et le chemin complet pour les relire. Exemple de recette, cinq pilotes puis des vagues de cinquante, maximum de concurrence configurable, arrêt sur première anomalie pour le premier essai. Les limites de débit et le délai d’observation doivent pouvoir être réglés indépendamment. Tester aussi le mode séquentiel. Le nombre de cibles ne doit jamais devenir implicitement le nombre de tâches simultanées.
7. Avant envoi, fige le serveur, la session, les droits vérifiés, le dépôt, les versions observées, la liste canonique, les exceptions, la fenêtre et les décisions. Invalide cette préparation si un paramètre change, si l’identité change ou si le délai expire. L’autorisation de l’opérateur porte sur ce plan. Aucune signature, publication ou installation automatique pendant une prévisualisation.
8. Définis une machine à états pour chaque couple poste et paquet. Distingue prévu, exclu, prêt, envoyé, accepté, en cours, conforme vérifié, refusé, expiré, interrompu avant émission et résultat inconnu. Après une coupure, relis d’abord les retours du serveur et l’état du paquet. Ne rejoue pas une écriture dont l’issue est inconnue. Prépare une reprise sur les seuls postes encore concernés avec confirmation distincte. Un arrêt ne doit pas faire croire qu’une demande déjà reçue par l’agent est annulée.
9. Sauvegarde les reçus strictement nécessaires avec durée de conservation et contrôle d’accès. Prévois un journal borné, reprise après crash, derniers succès contrôlés et export épuré. Isole les historiques par entreprise et compte. Le journal de 256 opérations en mémoire de la version actuelle ne remplace pas cette persistance.
10. Fournis une synthèse « puis-je continuer ? » par vague avec dénominateurs explicites. Le succès doit s’appuyer sur l’état du paquet ou une preuve contractuelle du serveur. Ne promeus pas la vague suivante sur la seule base de l’absence d’erreur réseau. Ajoute des raccourcis « Examiner les refus », « Relire les inconnus », « Reprendre les différés », « Voir dans Postes » et « Refaire la simulation ».

## 7. Console intégrée et CLI en Rust

L’expérience souhaitée reprend la rapidité d’une console de moteur de jeu. F12 et le raccourci de bascule reviennent à l’écran précédent. Tab complète les commandes, les flèches rappellent les entrées, Échap annule la saisie et Ctrl+L doit effacer les résultats et le rappel. Préserve l’aide latérale avec une fiche par commande, des exemples insérables et une recherche. La liste de commandes et la syntaxe doivent venir du même registre Rust dans la WebView et la CLI.

État de départ dans Rust/src/commands.rs, command_lang.rs et terminal.rs. Dix-sept commandes, options de mode, langage simple à appels C et variables locales. Les commandes de navigation, de filtrage vers Postes, de préparation de rapport et de nettoyage de l’écran sont spécifiques à l’interface. Les écritures ne sont pas pilotables depuis cette console. L’option --bench est un mode autonome hors ligne. Le dossier Exemples/Recettes contient seize fichiers .wx pour les lectures et simulations. La console graphique propose d’insérer ces recettes avant exécution.

### Essais immédiatement reproductibles dans cmd.exe

Depuis le dossier contenant le binaire de distribution, les commandes suivantes ne nécessitent aucune connexion au serveur.

~~~text
waptext-cli.exe --help
waptext-cli.exe help waves.plan
waptext-cli.exe --json help
waptext-cli.exe --demo hosts.count
waptext-cli.exe --demo hosts.stats site
waptext-cli.exe --demo hosts.count status ERROR site VA
waptext-cli.exe --demo waves.plan 5 50 sites
waptext-cli.exe --json --bench
~~~

Résultats clés attendus pour le jeu fictif de cette version, 2 844 fiches, quatre sites de 711 fiches, 42 erreurs sur le site VA et 1 896 joignables au total. La simulation écarte 948 fiches hors ligne et produit 39 groupes en comptant le pilote. Rejoue également les exemples en entrée standard avec le bon chemin après extraction.

~~~text
waptext-cli.exe --demo --json --stdin < "..\..\..\Exemples\Recettes\15-vagues-multisites.wx"
~~~

Dans l’onglet Console, essayer les expressions suivantes une par une sur un jeu de démonstration de la WebView ou un inventaire autorisé. Les valeurs sont des exemples. Le dernier appel ne fait qu’ouvrir la requête préparée.

~~~text
help hosts.filter
let site = "VA"; hosts.stats("status", "site", site);
hosts.filter("name", "P*", "site", "VA");
waves.plan(5, 50, "sites", "status", "ERROR");
open("Postes");
report(24);
~~~

Ne lance --sso que si le poste et le serveur de lecture ont été identifiés et que le contexte autorise la consultation. Le profil de lecture utilise l’identité Windows courante, indépendamment du compte désigné pour les interventions. Les limites du parseur sont 8 192 octets, 32 instructions, 16 arguments par appel et 1 024 octets par valeur. Les garder testées et visibles. La sortie JSON utilise ok, data et error, les codes de sortie sont 0 succès, 1 entrée ou sortie, 2 syntaxe, 3 connexion, 4 commande.

### Évolution demandée et règles du langage

- Fais un recensement des actions de l’interface. Génère une matrice avec libellé, commande canonique, ordre des paramètres, valeurs valides, droits, effets, préconditions, personnalisation, aide, exemples, mode hors ligne, simulation et tests. Chaque nouvelle action doit avoir une fiche d’aide issue du registre. Indique les manques. Ne crée pas une commande qui renvoie un succès factice.
- Sépare analyse lexicale, analyse syntaxique, typage, préparation du plan, décision et exécution. Ajoute des diagnostics positionnés avec ligne, colonne, paramètre et exemple valide, sans réafficher un secret. Interdire les substitutions shell, la lecture de variables d’environnement et l’évaluation de texte provenant des postes. Les alias ne peuvent pas augmenter les droits.
- Prévois des variables typées, tableaux bornés, commentaires, constantes, filtres composés, blocs conditionnels et boucles bornées sur une sélection figée. Les limites de ressources portent aussi sur les résultats, le temps et la profondeur. Les scripts ne peuvent jamais réactiver une commande masquée faute de droits. Options de confort proches des variables de console pour la taille des pages, le thème, la densité et les préférences de simulation.
- Les exemples suivants décrivent une cible de conception. Ils ne sont pas acceptés par la version 3.4-1. Préfère des types Selection, PackageRef, Plan et Receipt, impossibles à fabriquer à partir d’une chaîne non vérifiée.

~~~text
let groupe = selection.from_view("Postes");
let cibles = groupe.where(online == true && status == "TO-UPGRADE");
let lot = packages.plan(cibles, ["outil-test"], pilot = 5, size = 50);
lot.preview();
lot.diff();
receipts.summary(lot);
~~~

- Expose ensuite les mêmes opérations contrôlées que les boutons. Tous les changements doivent repasser par les mêmes vérifications, la confirmation humaine liée à la révision et le journal. Prévoir un mode non interactif d’analyse sans effet de bord. N’ajoute pas de paramètre pour passer les mots de passe dans la ligne de commande. Les tests de parité comparent les plans produits par deux entrées distinctes.

## 8. Service WAPT sur les postes et lanceur de paquets

### Horaires déjà préparés pour la recette

Le composant de planification est indépendant du programme technicien. Le générateur Rust/src/schedule.rs intègre le moteur Rust/horaires, le fichier de contrôle et le raccordement setup.py. L’écran Service WAPT permet de créer un paquet de développement non signé local-waptext-horaires. Le poste de pilotage n’a pas à être connecté à 7 h ou à 9 h. Le paquet doit être signé et publié dans un dépôt de recette puis cibler les machines destinataires uniquement. L’installation de l’interface du technicien ne crée jamais la tâche d’un agent.

L’exemple débute à 07:00 inclus et se termine à 09:00 exclu, les sept jours, en heure locale. Il existe un préréglage semaine 07:15–09:30, jusqu’à douze plages, une union des recouvrements, la traversée de minuit et un mode permanent. Par exemple pour le vendredi soir et le samedi matin, le jour de départ est 5.

~~~json
{"schema":1,"mode":"windows","windows":[{"days":[1,2,3,4,5],"start":"07:00","end":"09:00"},{"days":[5],"start":"22:30","end":"01:15"}]}
~~~

Le moteur ne reçoit ni hôte distant ni programme à lancer. Le raccordement gère une tâche locale visible WAPTEXT-Horaires, conserve le mode d’origine et le rétablit au retrait. Il ne supprime pas les anciennes tâches d’autres paquets. Contrôler les installations du précédent paquet de créneau avant un essai. Le service reste en manuel pour les créneaux, en automatique pour le mode permanent. Le service déjà désactivé doit être identifié et signalé séparément. Évite un arrêt définitif qui rendrait impossible la réception de la politique de réactivation par ce même agent.

À la sortie de plage, le moteur vérifie l’identité du processus et cherche deux réponses cohérentes d’inactivité sur le port local 8088, espacées de deux secondes. L’URL locale de départ est /tasks.json. Vérifie le contrat réel, le type MIME, le port, l’authentification, les clés running et pending avec la version déployée en recette. Ne conserve pas de contenu de tâche réel. Un état ambigu, une file occupée ou une réponse absente doivent différer l’arrêt. Cette vérification n’est pas atomique avec la commande d’arrêt. Cherche en priorité une garantie coopérative documentée de l’agent. Ne force pas la terminaison du processus et ne neutralise pas une activité en cours.

Recette obligatoire en laboratoire avant tout pilote. Contrôler veille et reprise, démarrage à 8 h 37, arrêt tardif, passage heure d’été et d’hiver, portable sur batterie, changement de fuseau, changement d’horaire pendant une tâche, connexion tardive au VPN, port différent, serveur injoignable, agent occupé, tâche étrangère du même nom, mise à niveau interrompue, retrait, mode manuel et mode automatique différé. Vérifier la révision du paquet réellement installée, les ACL du répertoire, l’historique du planificateur et le journal local borné. Rester prudent sur la compatibilité des versions Windows, des agents 32 et 64 bits et des chemins localisés.

Étape suivante, remonter par l’audit WAPT le mode, la révision, le dernier contrôle, le prochain changement attendu et le motif d’un report. Construire une vue « Horaires du parc » ouvrable par site ou par lot. Prévoir un calendrier d’exceptions, jours spéciaux, validation avant remplacement et retour temporaire au mode permanent. Pour la détection réseau optionnelle, dépendre uniquement d’un critère d’entreprise explicitement configuré, avec nouvelle tentative bornée dans la plage et explication des décisions. Ne pas injecter d’adresse interne dans le binaire générique. Ne confonds pas démarrage du service, mise à jour de l’index et installation de mises à jour.

### Bibliothèque d’interventions

Les EXE, MSI et scripts de différents langages passent par des paquets signés, versionnés et déjà approuvés dans le dépôt. Le lanceur de la version actuelle les sélectionne par nom. Il n’exécute aucun fichier brut sur un poste. Les recettes .wx locales interrogent le parc, elles ne sont pas des scripts déposés sur les agents.

Fais évoluer le catalogue vers des fiches de procédure. Indique finalité, plateforme, interpréteur requis, architecture, version, effets, besoin de redémarrage, résultat vérifiable, durée prévue et chemin de retour. Relie le manifeste d’un paquet à l’inspecteur, au workflow de signature et au pilote. Sépare les paquets de diagnostic et les changements. Implémente en priorité les contrôles d’espace disque, fraîcheur de l’inventaire, état de la file WAPT, paquets en erreur, version du client, redémarrage attendu, état du service, conformité de version, anomalies de site et doublons. Cherche d’abord les données déjà disponibles sur le serveur. Garde les scripts sources en revue avant publication et ne donne aucun accès à un interpréteur libre par le pont WebView.

## 9. Réglages, profils entreprise et fusion des données

### Modèles et règles d’initialisation

Le premier lancement doit être utile sans console officielle. Lire les paramètres WAPT accessibles et le profil utilisateur existant en indiquant l’origine de chaque valeur. Les priorités à tester sont une décision utilisateur validée, le profil hérité explicitement, une valeur découverte vérifiable, puis une valeur de repli sûre. Ne jamais suppléer une CA manquante par une désactivation de TLS. Le certificat HTTPS et le certificat personnel de signature ont des fonctions indépendantes. La perte d’un partage de signature ne doit pas rendre le tableau de bord inutilisable. Un utilisateur connecté ne doit jamais être incité à modifier la CA pour corriger une erreur de droits.

Vérifier le serveur HTTPS, la présence du client WAPT, WebView2, domaine DNS et NetBIOS, OU disponibles, préfixe, droits de lecture et capacités par serveur. Expliquer une absence de pouvoir ou une donnée indisponible. Ne pas sonder de réseaux ou deviner des serveurs. La détection repose sur la configuration locale, le serveur autorisé et le domaine de l’ordinateur. La configuration générique doit fonctionner sur un poste hors domaine pour les usages disponibles.

Utilise le profil générique par défaut. Ne retire pas une OU de sa portée par simplification de chaîne. Tester les DN échappés, virgules, accents et l’imbrication. Les suggestions de branche ne valent pas délégation. Séparer lecture et écriture. Une OU racine ou extérieure est refusée pour les changements.

### Importer sans dégrader les données

La version de départ sépare les préférences et la base de lieux. Dans Sites et lieux, l’import projette le CSV GLPI Pilot sur les identifiants de lieux, les communes, les libellés, les alias et les coordonnées utiles. Aucune personne ni adresse détaillée ne doit être nécessaire. Pour Pesto l’import se limite aux déclarations de site reconnues, notamment OUSite, Nom, OU et les tags littéraux pris en charge. Pour Domenia, la préférence de thème d’un export v1 compatible peut être reprise. Le détail des structures reconnues et des refus se trouve dans Rust/src/studio/locations/merge.rs, locations/pesto.rs et Rust/src/settings.rs. Ne confonds pas ce périmètre avec une reprise de toutes les configurations.

1. Définis un format versionné, avec application source, version du format, organisation logique, révision, sections, date et inventaire des propriétés portables. Garde des exemples synthétiques valides et invalides pour chaque version. Fournis une migration pure avec test aller et retour. Ne crée pas une dépendance aux emplacements de développement de l’auteur.
2. Chaque importeur doit lire un format précis, borner la taille et la profondeur, refuser les ambiguïtés et ne garder qu’une liste de champs connus. Aucun secret Windows, mot de passe, clé privée, cookie, certificat privé, jeton, session, connexion réseau ou commande système ne doit être copié. Les données de comptes, les listes nominatives de postes et l’historique d’interventions sont exclus du profil portable par défaut. Aucune évaluation dynamique d’un fichier de configuration.
3. Propose les stratégies compléter les champs vides et fusionner les alias, conserver l’existant, remplacer les conflits et remplacer l’ensemble. Prévisualise précisément les éléments ajoutés, complétés, contradictoires, ignorés, supprimés et inchangés. Chaque ligne affiche sa provenance. Permets une correction manuelle des cas ambigus. Appliquer à partir d’un instantané encore valide, enregistrer atomiquement et fournir un retour à la version précédente. Une deuxième importation identique doit être sans effet.
4. Pesto, examiner Pesto-configuration.json, cfg.json et les lectures réellement présentes dans les sources. Rapprocher OUBase, OUSite, NameCatalogue, Site, Service, NamingConvention, CONF, Prefixe, PreprodSite et Domaine quand ils existent. Exclure les champs de jonction, les secrets et les méthodes d’exécution. Séparer modèle de nom, règle d’affectation du service, exception du staging et périmètre de l’annuaire. Une configuration décrivant une entreprise étrangère s’ouvre en prévisualisation uniquement.
5. Domenia, examiner le format de domenia.preferencesExport et le tableau items de la disposition. Conserver les identifiants, la source, la clé, la représentation, la taille, le titre, la pause, le groupe, la hauteur, la visibilité et le lien de requête quand ils ont un équivalent. Reprendre le principe de board-transfer.js avec prévisualisation puis application, vérification que le fichier et les choix n’ont pas changé. Une liaison de requête manquante devient un widget à reconnecter. Ne jamais exécuter une requête importée pendant la migration.
6. GLPI Pilot, créer un rapprochement explicite de la hiérarchie VilleId et des sites avec les OU reconnues. Gérer les alias partagés, coordonnées manquantes, communes homonymes et établissements regroupés. Un rapprochement exact par code et une proposition par ressemblance ont des statuts différents. Respecter les corrections locales lors des mises à jour.

### Régression de localisation à reproduire

Générer un parc où presque toutes les lignes portent Default-First-Site-Name. Cette valeur technique ne donne pas une agence. Vérifier le site métier issu des règles de nommage et de l’OU, le code brut, la source choisie, le service et les divergences. Afficher les conflits entre code, OU et alias. Toute correspondance ambiguë reste à arbitrer.

La carte embarquée affiche les lieux de rattachement. Elle ne localise pas physiquement les utilisateurs. Les distances directes ne sont pas un temps de route. Conserver les crédits du fond local et du référentiel. Pour le produit générique, prévoir des fonds géographiques optionnels et autorisés avec contrôle d’emprise, échelle, coordonnées et affichage hors ligne. Aucun appel de géocodage externe contenant des identifiants internes. Cliquer sur un lieu doit ouvrir les mêmes fiches que le filtre correspondant du tableau.

## 10. Tableau de bord, inventaire et ergonomie de terrain

- Reproduis le parcours Requêtes WAPT → Inventaire → graphique → Ajouter au tableau de bord. Tester catalogue, déploiement, par poste et rapport existant. Les rapports numérotés de la version précédente doivent rester lisibles. Vérifier l’origine, la dernière actualisation, la taille, l’ordre, la suppression, la restauration après redémarrage et la différence entre actualisation locale et nouvelle requête. Une lecture d’inventaire ne doit jamais déclencher une rafale de rapports.
- Un rapport reste un tableau par défaut. À la demande, proposer anneau ou camembert, histogramme, barres et courbe avec axe, calcul, granularité temporelle, catégories et affichage des autres. Un nombre de lignes ne doit pas être présenté comme un nombre d’UUID. Assurer une alternative tabulaire, les contrastes, la navigation clavier et l’information au survol ou à la prise de focus.
- Les cases à cocher de plusieurs widgets filtrent le tableau inférieur. Tester « Au moins un » et « Tous », le cumul avec le filtre global, le retrait d’une catégorie et « Afficher dans Postes ». Une catégorie issue d’une requête sans identifiant de poste fiable doit conserver le graphique sans devenir une cible de déploiement. Invalider les résultats d’un ancien serveur, les correspondances après actualisation et les réponses tardives.
- Une fiche sélectionnée depuis le tableau doit être retrouvée sans recopier son nom. Conserver le nom complet et la clé WAPT. Tester le poste local, une machine distante, un nom court dupliqué, une fiche sans DNS, le changement de cible pendant un chargement et un passage d’un écran à l’autre. Ne jamais remplacer une cible invalide par la machine du technicien.
- L’inventaire WAPT reste la première source, même avec un compte administrateur. Matériel, logiciels, paquets, propriétés imbriquées, WMI et DMI déjà remontés, journaux d’installation et date de fraîcheur. Garder la recherche et la copie sélective. Un poste hors ligne peut avoir un inventaire exploitable. Un inventaire ancien ne doit pas être affiché comme un diagnostic instantané.
- Le volet Inventaire Windows en direct de Rust/src/ops/hardware.rs est un complément manuel. Vérifier les quatre requêtes de matériel autorisées, la résolution de l’UUID et du FQDN dans la révision active, le refus sur le poste local, l’accès refusé, l’absence de réponse et l’expiration du profil. Un refus ne supprime pas le relevé serveur. Aucun WMI au simple affichage. Le Bilan Windows est une action générale distincte.
- Le partage C$, le cache et les journaux doivent expliquer clairement quel compte Windows est utilisé. Préserver les connexions existantes. Distinguer une session SMB incompatible, un poste non joignable, une autorisation insuffisante et une absence de chemin. Tester aussi les postes avec une installation WAPT hors du chemin standard.
- Conserver les thèmes clair, sombre et système et vérifier les captures aux facteurs 100, 125, 150 et 200 %. Largeurs prioritaires 1 280, 1 366, 1 440 et 1 920 pixels. Aucun bouton d’action critique sous une barre fixe. Chaque erreur persistante doit indiquer l’opération, le périmètre, la source et une reprise raisonnable. Ne pas enfouir les erreurs dans la seule barre du bas.

## 11. Comptes, délégations, annuaire et WADS

Garde deux contextes bien visibles, la session de consultation WAPT et l’identité d’intervention facultative. L’authentification Windows Kerberos disponible sur le serveur reste le parcours initial. Aucune réutilisation silencieuse du compte technique dans WAPT. L’opérateur peut ouvrir un profil d’administration en début de session, à la demande ou pour un rôle précis. Une annulation laisse la consultation accessible. La mémorisation est facultative, avec protection liée à l’utilisateur Windows, expiration explicite pour les sessions et possibilité d’oubli. Ne jamais promettre qu’une donnée protégée par DPAPI utilisateur n’est accessible que pendant une session de connexion. Ne jamais importer un ancien secret du registre, ni inscrire un secret dans une capture, un argument, une URL, une trace ou un export.

Tester les erreurs au démarrage avant même l’ouverture de session, les sessions expirées après lecture, refus d’autorisation, CA inaccessible sur partage et erreur de certificat client. Une nouvelle authentification ne rejoue jamais une écriture. Les journaux gardent un identifiant de corrélation, la phase, le code et la durée. Prévoir un aperçu avant export avec marqueurs synthétiques de contrôle de fuite.

Pour le module annuaire, commencer par les lectures déléguées, les OU imbriquées, les groupes et la réconciliation. Documenter les limites actuelles d’échantillonnage et d’historique. Porter les fonctions manquantes de Domenia par écran avec preuve de comportement, notamment comparaison durable, reprise des lectures paginées, historique des changements et dispositions. Aucun droit supplémentaire ne se déduit de l’affichage d’un bouton. Les écritures non couvertes restent explicitement indisponibles.

Pour le nommage Pesto, conserver l’identifiant stable AD, vérifier l’unicité du nom et la capacité du service, revalider la proposition immédiatement avant mutation. Si le renommage réussit et le déplacement échoue, proposer de reprendre uniquement le déplacement après relecture de l’identité. Ne déclenche jamais une seconde mutation sans vérifier la première. Pas de redémarrage automatique. La réservation multi-techniciens et la reprise durable ne sont pas acquises. La mise en domaine reste exclue de tous les outils, y compris la console.

Pour WAPT Enterprise, relire les contrats déjà implémentés pour ACL et WADS. Documenter par version les opérations exactes, leurs prérequis, leur rôle, le mode de vérification et les limites. Utiliser uniquement des interfaces confirmées et des essais de recette autorisés. Traiter les différences de version comme des capacités à vérifier. Ne jamais modifier les tables du serveur directement ou reconstruire une adresse d’API par supposition. Ne pas confondre mise en file WADS et démarrage PXE effectif. Un déploiement d’image est une opération distincte pouvant effacer les données. Aucun test de réinstallation réelle ne fait partie du benchmark. Aucun changement de sa propre délégation ou de celle d’un tiers pendant la recette de lecture.

## 12. Banc de test, preuve et qualité de livraison

### Étape autonome sans installation

Depuis le dossier Banc du ZIP générique ou le répertoire du binaire compilé, lancer trois séries en invite cmd dans un espace de test privé. Les redirections visent uniquement de nouveaux fichiers de mesure. Le benchmark autonome n’interroge ni WAPT ni AD. Adapter le chemin des recettes si nécessaire.

~~~text
waptext-cli.exe --bench
waptext-cli.exe --json --bench > bench-windows-01.json
waptext-cli.exe --json --bench > bench-windows-02.json
waptext-cli.exe --json --bench > bench-windows-03.json
waptext-cli.exe --demo --json --stdin < Recettes\15-vagues-multisites.wx
~~~

Chaque série chauffe cinq fois chaque scénario puis mesure cinquante appels avec vérification du résultat. Le p95 utilise le rang 48 sur 50 valeurs triées. Conserve le système, l’architecture, le type de compilation, la version, la médiane, le p95 et les valeurs brutes. Vérifie que le jeu est bien fictif et que le binaire est optimisé. Ne compare pas un binaire debug à une release. Les mesures sous Linux ne permettent pas de prédire les performances du poste Windows.

### Étape Windows et WebView2

Mesurer séparément début de processus → fenêtre interactive, connexion → dernière page de données, réception → premier tableau complet, saisie → stabilisation du filtre, ouverture de fiche, simulation de campagne et abandon. Utiliser une horloge monotone. Répéter à froid et à chaud. Noter p50, p95, taux d’erreur, mémoire de travail du processus et des sous-processus WebView2, version Windows et version du moteur. Isoler les délais réseau. Sur une session factice, effectuer vingt cycles de changement de vue, filtre, déconnexion et reconnexion. Chercher les écouteurs en double, réponses périmées, sélections abandonnées, pics mémoire et requêtes répétées. Ne pas prendre de captures du parc réel pour le dossier de référence.

Propose des budgets mesurables après la première référence. Objectifs provisoires pour 3 000 postes déjà en mémoire, filtre perceptible en moins de 150 ms au p95, changement de page en moins de 100 ms et simulation de vagues en moins de 500 ms. Si le banc montre d’autres ordres de grandeur, fournir les traces et revoir les budgets. Aucune valeur n’est une mesure tant que le test correspondant n’a pas été effectué.

### Matrice minimale de non-régression à étendre

| Cas de recette | Contrôle d’acceptation |
|---|---|
| 0, 1, 48, 99, 100, 101, 2 000, 2 843, 2 844 et 10 000 fiches | Le compteur, la dernière page et la sélection complète concordent avec les données disponibles |
| 48 résultats après un parc beaucoup plus grand | Distinguer périmètre serveur, filtre local, erreur de pagination et réponse incomplète. Aucun retrait massif déduit |
| Changement de serveur, de profil ou de révision | Les confirmations, résultats et cibles périmés sont invalidés |
| Cible en double, absente ou contradictoire | L’écart apparaît dans un groupe consultable et la cible est exclue des écritures |
| Filtre masque une partie du lot | Compteur exact, réaffichage ou restriction explicite avant préparation |
| Double clic, requête lente, délai expiré | Aucun envoi en double. Un statut inconnu survit à la reprise |
| Erreur dans la première vague | Les suivantes ne partent pas. Le détail déjà connu est conservé |
| Installation réussie après déconnexion | Le rapprochement se fonde sur un état relu |
| Paquet retiré ou révision remplacée | Nouvelle simulation exigée |
| Refus WMI, SMB, annuaire ou CA | L’erreur indique la bonne couche et ne déclenche pas d’essais avec d’autres comptes |
| Site AD par défaut, nom exploitable, OU incohérente | Le site technique reste lisible et le doute métier apparaît |
| Widget inventaire ajouté deux fois, rapport vidé | Les compteurs et les périmètres ne doublent pas |
| Import partiel, fichier invalide, fichier relu | Aperçu, refus sans écriture partielle et idempotence |
| Service occupé à 09:00 | Arrêt différé et trace, puis réévaluation en heure locale |
| Désinstallation du paquet horaire | Seule la tâche du paquet est retirée et le mode de départ est restauré |
| Migration d’une installation gérée | Sauvegarde vérifiable et restauration exacte du menu en cas de retrait |
| Installation personnelle | Aucun remplacement du menu central et aucune tâche d’agent ajoutée |
| Diagnostic exporté | Pas d’identifiant, secret, ticket, requête complète, chemin d’utilisateur ou contenu WMI |

### Organisation du travail en parallèle

Si les agents sont disponibles, sépare les domaines sans écrire simultanément dans les mêmes fichiers. Un responsable d’intégration garde le registre, les changements de versions, l’assemblage, l’installation et la décision finale. Un agent vérifie les lots et le client WAPT, un autre les profils, les sites et les rapprochements, un autre l’interface et la recette Windows. Redistribue ensuite les relectures pour que chaque changement soit relu par une personne ou un agent différent. Utilise des tests avec données artificielles en parallèle. Sérialise les essais qui demandent le planificateur, une session de domaine ou un serveur de recette.

## 13. Portage Rust et suite des livraisons

L’objectif reste un noyau métier et des opérations 100 % Rust. Mesure la part restante par fonctionnalité et responsabilité. Le nombre de lignes ou de fichiers ne mesure pas la parité. Ne déplace pas le JavaScript dans une chaîne Rust pour déclarer le portage terminé.

1. Extraire d’abord les calculs de sélection, d’agrégation, de périmètre, de validation et de contrôle de droits restants dans des modules Rust testables sans WebView. Unifier les types de la GUI, de la CLI et des tests.
2. Remplacer les messages libres du pont par des requêtes typées et des erreurs stables. Valider chaque champ et borner les ressources, invalider une réponse tardive, préserver le comportement visuel. Le texte provenant d’un rapport ne doit jamais être interprété comme du HTML ou une instruction.
3. Pour chaque écran, capturer l’état initial avec des données synthétiques, porter une interaction, rejouer les parcours clavier et souris, comparer visuellement les écrans. Préserver tailles, densité, thèmes, accessibilité et ordre de navigation. Un rendu Rust vers HTML ou une vue Rust compilée en WebAssembly peuvent être évalués si compatibles avec la WebView déjà livrée. Privilégier la solution qui garde le produit utilisable et réduit réellement le code impératif du pont.
4. Réduire les adaptateurs WAPT au strict contrat d’installation de la version ciblée. Le moteur horaire est en Rust. Le raccordement Python d’installation de la tâche est encore significatif. Le porter dans un installateur local Rust spécifique, conservant les contrôles d’identité, la propriété du dossier et les retours arrière. Tester qu’un paquet technicien déployé par erreur sur un poste agent ne planifie rien. Ne pas annoncer la disparition d’un langage si ce dernier reste utilisé.
5. Maintenir une matrice de remplacement de la console officielle, ligne par ligne. Le retrait d’une dépendance exige une preuve fonctionnelle. Les composants WAPT serveur, client et outils de signature utilisés restent des prérequis quand la fonction en dépend. WAPTEXT ne remplace pas l’agent du parc.

### Définition d’une étape livrée

Fournir le numéro de version cohérent, la liste des fonctions ajoutées, la liste explicite des fonctions partielles, les changements d’interface, la recette, une archive de sources autonome, le ZIP Windows x64, les paquets WAPT distincts et les empreintes des éléments avant ou après signature selon le cas. Indiquer clairement l’origine des mesures, les plateformes non essayées et tout écart de sécurité ou de compatibilité. Ne pas créer de publication ni utiliser la signature d’entreprise sans autorisation. Préserver les données de l’utilisateur, les configurations et les outils externes à la portée du paquet.

En fin de session, mets à jour docs/REPRISE.md et, si disponible, la fiche privée KBZA du bon projet. Donne au prochain opérateur une commande de test immédiatement utile et la prochaine anomalie à reproduire. En cas de manque d’accès au domaine, termine quand même les tests autonomes, les corrections de code, la vérification des paquets et la documentation. Si le temps est limité, privilégie systématiquement l’intégrité des sélections et la vérifiabilité des résultats de déploiement avant de commencer une nouvelle fonction.


## 14. Ordre de reprise actualisé et dépendances bloquées

Lis ce chapitre avant de choisir le premier chantier. Commence par compiler les applications et rejouer le banc autonome sur le PC Windows. Vérifie le nouvel atelier et les profils. Stabilise ensuite le parcours « Débloquer » sur une seule cible de recette avant de proposer des lots. Les étapes suivantes concernent les vagues de paquets, le suivi après interruption, les comptes et les vues. Les objectifs d’ergonomie, de parité et de portage restent communs à tous les chantiers.

### Confidentialité et configuration indépendante

Le dépôt GitHub est destiné à être public. Il ne contient que les sources génériques, des noms synthétiques, des jeux fabriqués, des guides non nominatifs et un workflow manuel Windows. Les données réelles restent dans un dossier privé hors dépôt, même pour les essais. Aucun export métier, journal d’exécution, capture de travail, domaine réel, chemin de partage réel, référence de poste, nom d’utilisateur, certificat, empreinte d’un serveur interne, clé ou sauvegarde de profil dans les commits, messages, issues, demandes de fusion, logs CI ou artefacts publics. Inspecte les chemins, les contenus et l’historique avant chaque envoi. Un fichier supprimé au dernier commit peut rester dans les parents. Ne mets aucun accès à la production dans Actions. L’édition de démonstration a une identité de paquet et un dossier propres. Toute migration depuis une version interne se traite hors du dépôt.

La nouvelle application Atelier est un programme autonome. Ses entrées sont les exports locaux sélectionnés. Elle produit un ZIP en lecture seule vis-à-vis des sources. Tester d’abord Atelier/Exemples. Importer le CSV villes et sites, la projection OUSite et TAGS, et les préférences d’interface version 1. Le format WAPTEXT-Master-1 contient sites et thème. Il ne prend en charge ni une configuration AD complète, ni les tableaux de bord de toutes les autres applications. Pour ajouter une source, documenter son schéma réel et construire une donnée de test fictive minimale. Signaler les données ignorées. Conserver les liens traçables sans recopier les chemins d’origine. Les associations manuelles doivent survivre à l’évolution des sources et les modifications locales doivent pouvoir être annulées.

Dans l’édition générique, Rust/src/master.rs lit au démarrage ou au premier usage le fichier facultatif %ProgramData%\WAPTEXT\WAPTEXT-Master.json. Le lecteur traite uniquement les lieux et le thème. Vérifie l’absence du fichier, un fichier endommagé, les doublons, les liens, l’impossibilité de lecture, la priorité des choix utilisateur et l’absence d’effet sur la connexion ou les droits. Prévoir un paquet interne séparé pour le master, avec accès en écriture réservé aux administrateurs et sauvegarde avant mise à jour. Tester deux profils Windows distincts. Aucune configuration réelle ne doit être nécessaire à la compilation publique.

### Débloquer une intervention

Accès voulus par clic droit sur une ligne de Postes, depuis la fiche, le paquet en défaut, Service WAPT, le détail d’une campagne et les journaux liés. Utilise un seul assistant. Ouvrir la commande ne change rien au poste. Affiche d’abord le nom complet et l’UUID, le dernier contact, l’âge du relevé, la tâche active connue, ce qui est en attente et les preuves manquantes. La sélection globale et les filtres restent intacts. Un changement de cible, de compte, de révision, de serveur ou de périmètre invalide l’aperçu.

Chantiers/Depannage/repair_control.rs est un prototype Rust de transformation pure et testable du contrôle. Chantiers/Depannage/assistant.patch apporte le prototype d’interface. Vérifier git apply --check puis l’éprouver dans une branche de travail. Le test test-deblocage.js injecte la réception des réponses en mémoire et utilise le dossier Rust avec le patch appliqué. Il ne démontre ni l’existence de la route serveur, ni l’efficacité de la réparation sur une machine. Ne propose pas cette commande en production avant raccordement du contrôleur et tests autorisés. Branche la réponse RepairHost dans receive après remise à zéro de l’action en cours. Valide les requêtes par types Rust côté moteur. Conserve une référence serveur au plan exact et à sa révision. Schéma à rapprocher du patch, avec des opérations read, detach et restore, des champs uuid, revision, target, term et stamp et des réponses ready, detached, restored et unknown. Le navigateur ne décide ni de la cible finale, ni des octets signés.

1. Lire les données renvoyées par WAPT, dont last_update_status et les états de tâches. Une information absente ne signifie jamais que la file est vide. Pour une installation en cours ou une réponse trop ancienne, présenter le doute et proposer une relecture. Ne pas purger les tâches ou le cache. Distinguer « consulter », « vérifier le service » et « agir ».
2. En cas de service bloqué, proposer l’action existante RestartService séparément avec vérification de droits et confirmation nominative. Écarter une installation active. Relire le statut du service et les remontées ultérieures de l’agent. Un service reparti ne prouve pas qu’un paquet est installé. Ne jamais associer automatiquement un redémarrage du poste.
3. En cas de dépendance directe incohérente du paquet machine, proposer « Retirer et rétablir la dépendance ». Exiger une identité stable, un paquet hôte existant et vérifié, la délégation adaptée et le signataire prévu. Écarter ambiguïté, homonymes, dépendances de groupes, règles AD implicites, doublons, scripts inattendus, restrictions de version non comprises, colis différents ou données périmées. Lire les capacités du client WAPT installé et la documentation de sa version. L’édition d’un hôte absent peut initialiser un modèle neuf. Ne jamais publier un modèle vide créé par erreur.
4. Montrer les deux différences attendues avant écriture. Conserver le terme entier avec contrainte de version, position et ordre des autres entrées. Ne rien changer aux autres dépendances ou conflits. Préparer un reçu durable interne avant le retrait, avec phase, version et empreinte attendues et sans secret. Après confirmation, signer puis envoyer une première révision. Relire la version réellement disponible et vérifier le contenu avant de préparer la seconde étape. Ne pas utiliser les actions de désinstallation ou d’oubli du paquet comme substitut au retrait de la dépendance.
5. Pour la remise, revérifier la cible, la délégation, la version et l’absence de modifications concurrentes. Afficher la restauration exacte, confirmer, signer puis envoyer la révision suivante. Incrémenter chaque révision une seule fois. Relire le serveur puis suivre l’état du client séparément. Tout résultat ambigu reste « à vérifier ». Ne pas réessayer automatiquement une écriture dont le résultat est inconnu. Après une coupure, reprendre uniquement la phase manquante après relecture. Laisser une alerte visible tant que la dépendance manque. Tester annulation, déconnexion, expiration, concurrence, réordonnancement, erreur de signature et arrêt juste après chaque phase.
6. Sur un lot, partir d’un pilote unique et attendre la preuve de rétablissement. Arrêter la vague au premier état indéterminé ou à la première restauration incomplète. Aucun envoi en masse pendant les essais de l’assistant. Journaliser les résultats séparément par poste et préserver les opérations déjà terminées.

Références à vérifier avant de choisir l’adaptateur de la version de recette

- https://www.wapt.fr/fr/doc-2.6/wapt-command-line-interface.html
- https://www.wapt.fr/apidoc/wapt-2.6/windows/_modules/common.html

### Navigation

Chantiers/Navigation/nav.css et nav.js sont des propositions séparées. Vérifier le point d’insertion au dernier chargement de style et après updateTarget et show pour l’Accueil. Prévoir un accès permanent à la recherche, à la sélection, à la cible active, à l’état WAPT et au compte dans la barre supérieure. Regrouper les fonctions secondaires par contexte. Ne pas masquer une alerte par une navigation. Un bouton d’action principal, des options avancées repliables, des raccourcis clavier visibles et des panneaux accessibles à la souris comme au clavier. Tester thèmes, zoom, densité, petite fenêtre et très grand écran. Conserver les écrans existants tant que les nouveaux n’ont pas prouvé leur parité.

### Livraison attendue

À chaque itération donner le commit, les tests exacts et leurs limites, les commandes pour rejouer, les mesures du banc et les fonctions réellement utilisables. Tenir à jour une matrice du besoin jusqu’au test. S’assurer que les commandes du terminal, les menus et le clic droit utilisent les mêmes validations. Garder séparés les exécutables et les paquets WAPT de recette, les réglages privés d’organisation et les projets de référence. Terminer le travail autonome tant qu’une vérification ou un correctif reste possible.

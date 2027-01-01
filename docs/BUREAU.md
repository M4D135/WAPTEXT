# Bureau et onglets de travail

Cette branche regroupe les outils dans une seule interface. La navigation reprend les usages de la [console WAPT Enterprise 2.7](https://www.wapt.fr/fr/doc-2.7/wapt-console-usage.html). Les dispositions s’appliquent aux vues WAPTEXT et ne nécessitent aucune console tierce. Ce travail est expérimental.

## Prendre en main la console

Ouvrez **Inventaire** pour retrouver la page **Postes**. Sélectionnez un site ou une branche dans la colonne de gauche. **Tous les postes** retire ce périmètre. La recherche et les cases cochées restent en place. Vérifiez le nombre de postes masqués par le filtre avant toute opération.

Les unités sont celles du relevé WAPT. Une unité absente, un groupe vide et des groupes non lus sont des situations différentes. Utilisez **Explorateur AD** pour consulter l’annuaire. Une hiérarchie complexe dont le chemin ne peut pas être découpé sans ambiguïté reste affichée sous son nom complet.

Cliquez sur une case ou utilisez Ctrl + clic pour ajouter ou retirer une ligne. Maj + clic sélectionne la plage dans l’ordre actuel. La flèche droite ouvre l’aperçu du poste actif et Échap le referme. Glissez la séparation pour modifier la largeur. L’aperçu reste en superposition quand la place manque.

Le signe **+** affiche les sections autorisées. Le menu d’un onglet permet de l’épingler ou de le fermer. Ses flèches gauche et droite déplacent le focus. Avec Alt, elles déplacent l’onglet. La fermeture d’un onglet retire le raccourci de la barre. Une section reste accessible par ses entrées habituelles.

## Répartir les sections

1. Visitez deux sections compatibles, par exemple **Inventaire** et **Dépôt privé**.
2. Revenez dans l’inventaire et ouvrez **Répartir**. Choisissez un côté ou deux tiers. La vue courante occupe la partie foncée du pictogramme. Les autres places suivent l’ordre de consultation. Le trio et les quarts nécessitent trois ou quatre sections compatibles déjà visitées.
3. Vous pouvez aussi glisser un onglet vers un bord. La surface colorée indique la position proposée. Échap annule le geste.
4. Cliquez sur l’en-tête du volet à consulter pour l’activer. Les commandes de l’autre volet sont inertes. Le premier clic sur un volet inactif ne lance aucune de ses commandes. L’activation d’une section suit le parcours habituel, y compris les lectures prévues à son ouverture.
5. Pour revenir à une seule section, ramenez le titre dans la barre d’onglets ou choisissez **Tout réunir**. **Annuler le placement** rappelle la disposition précédente si elle est encore disponible.

Les emplacements restent en mémoire pendant la session. Une nouvelle lecture invalidante, le masquage, une fonction coupée ou une fenêtre trop petite peuvent réunir les sections. Les écrans sensibles, notamment les comptes et les secrets, restent seuls. Le nombre de volets n’ajoute aucun droit. La mosaïque conserve une seule sélection, un seul pont natif et un seul circuit de confirmation.

### Fenêtres Windows

Dans la console, **Alt + Espace** ouvre le menu système. **Placer cette fenêtre** propose les moitiés, les quarts, les tiers et le centrage dans la zone utile de l’écran courant. Les dimensions minimales restent prioritaires sur un petit écran. La barre de titre conserve le comportement de Windows.

La fonction **Deuxième fenêtre**, désactivée initialement, autorise une projection en lecture seule du parc, de la fiche éligible ou du journal. Une seule projection est disponible. L’ouverture d’une autre projection remplace la précédente. Le détachement interactif décrit ci-dessous demande aussi la répartition des sections. L’ouverture de fenêtres web arbitraires reste bloquée.

## Correspondance des parcours

| Repère de la console WAPT | Accès WAPTEXT | Portée et contrôle |
| --- | --- | --- |
| Serveur, connexion et client | Serveur, bouton de connexion, Client WAPT | Connexion et droits existants. Tests de l’accès et des profils |
| Agent et consultation d’un poste | Agent, fiche, Service WAPT, Cache, Journaux | Commandes selon les droits et le poste vérifié. Tests de la fiche |
| Affichage et recherche | Affichage, Inventaire, Ctrl + K, filtres du tableau | Tri, colonnes, recherche et périmètre. Tests du bureau et du tableau |
| Arborescence et groupes | Sites, unités déclarées, groupes du relevé étendu | Aucune lecture AD par le simple choix d’une branche |
| Édition et clic droit | Menu contextuel de ligne et commandes de la fiche | Seulement les gestes pris en charge. Tests des menus |
| Synthèse, logiciels, matériel, paquets et tâches | Fiche du poste et aperçu de la ligne | Les lectures de détail suivent leurs parcours habituels. Tests de l’aperçu et des onglets |
| Mises à jour de l’agent | Inventaire, préparation des actions à distance | L’index et la mise à niveau sont distincts. Aucune commande d’envoi implicite |
| Dépôt privé et développement | Paquets, Dépôt privé et Atelier de paquets | Catalogue, dépendances, panier et préparation selon la version |
| Windows Update et audits | Logiciels et correctifs, fiche du poste | Lectures disponibles, sans promesse de gestion complète des stratégies |
| Rapports | Requêtes WAPT, Tableau de bord, Supervision | Requêtes et graphiques pris en charge |
| WADS et habilitations | Paquets, WADS, Serveur, Droits et ACL | Écritures non prises en charge en 2.7 toujours bloquées |
| Dépôts secondaires et certificats publics | Informations exposées dans les vues existantes | Pas de gestionnaire autonome équivalent vérifié |
| Outils supplémentaires | Outils, WAPTEXT, + et navigation latérale | Annuaire, carte, console clavier, garanties, lots, interventions et réglages |

La documentation publique présente notamment des captures anglaises 2.7.0.18080. La comparaison visuelle avec une édition française 2.7.0.19718 à DPI identiques reste à réaliser. Le thème, les fonctions et la compatibilité des configurations restent distincts.

## Vérification

Les essais de `Tests/test-bureau.js` utilisent le pont fictif de la console. Ils vérifient les effectifs jusqu’à 10 000 postes, les dernières lignes, les gestes de sélection, la navigation et la stabilité de l’état au fil de 30 répartitions. Les suites `test-apercu.js`, `test-postes-tableau.js`, `test-onglets.js`, `test-confort.js` et `test-deuxieme-fenetre.js` complètent la couverture. Les contrôles de types Windows ne mesurent ni les DPI physiques ni les déplacements entre écrans.

À vérifier sur un bureau Windows isolé avec données fictives, notamment le changement d’écran pendant un placement, les dimensions minimales, le lecteur d’écran, les menus système dans les deux cadres et la fermeture pendant une confirmation.

## Personnaliser le bureau

Le Trio garde deux rangées distinctes pour le menu et les onglets. Le titre actif et le bord du tableau indiquent le volet qui reçoit les commandes. Dans la disposition de départ, le moniteur bleu représente l’inventaire, le moniteur violet la fiche, et le paquet vert le dépôt. Le libellé accompagne chaque icône de volet. Le filet violet en début de ligne marque le poste courant, même quand aucune case n’est cochée.

Dans un inventaire étroit, survolez les pictogrammes pour lire les libellés. La touche Tab parcourt aussi les commandes en dehors de la partie visible. Le contraste renforcé et les couleurs imposées par le système conservent leurs propres indicateurs.

Le menu **Affichage → Personnaliser le bureau** ou Alt + P donne accès à trois emplacements. Réglez la largeur de la barre latérale, la hauteur des lignes et les actions rapides. Glissez la limite droite de la barre ou la séparation sous l’arbre. Dans une mosaïque, vous pouvez également déplacer les séparateurs au clavier. Les flèches s’appliquent à la poignée qui a le focus.

- Alt + M ouvre **Répartir**. Alt + R réunit et Alt + Z annule le placement précédent.
- Alt + flèche sur un titre permute les volets. Le glissement au centre d’un autre volet les permute aussi. Un dépôt au bord divise la surface. Le retour dans la barre réunit les vues.
- Alt + D utilise la fenêtre de consultation si la fonction et la section le permettent. Alt + Espace ouvre le menu système de la fenêtre Windows pour la placer sur son écran.
- **Enregistrer** conserve l’ordre et les épingles des onglets, les sections disposées, les proportions, les dimensions et la visibilité des actions rapides. **Charger** demande des sections déjà visitées et encore autorisées. Aucun poste, filtre, mot de passe ou lot n’est enregistré dans une disposition.
- **Rétablir le bureau Trio** place Inventaire à gauche, Fiche du poste en haut à droite et Dépôt privé en bas à droite. Visitez ces trois sections au préalable. Si elles ne sont pas prêtes, la commande rétablit les dimensions et les onglets sans ouvrir de données à votre place.

L’enregistrement passe par les préférences d’affichage de WAPTEXT. Le noyau vérifie la liste des sections et les bornes. Un refus rétablit les sauvegardes connues. Les réglages de colonnes, de thème et des fonctions gardent leur circuit habituel. Le test `Tests/test-bureau-reglages.js` vérifie la position des volets, l’absence d’appel métier et le masquage. Les essais Rust de `prefs::bureau` couvrent l’import et les refus.

### Onglets indépendants dans la branche de développement

Activez **Deuxième fenêtre** et la répartition des sections. Visitez une section compatible. Le clic droit sur son onglet, **Répartir**, le glissement hors du cadre ou Alt + Maj + D demandent une fenêtre interactive. Une seule fenêtre par section est admise. Alt + D garde son sens initial pour une projection en lecture seule.

Chaque onglet reste dans la barre. Un clic sur son titre rappelle sa propre fenêtre, même réduite. Si vous avez entre-temps basculé vers un autre programme, Windows signale la fenêtre sans interrompre votre travail. Alt + Espace puis **Déplacer vers un écran** montre les écrans connectés et coche celui de la fenêtre. La liste est relue à chaque ouverture. Si la configuration change pendant le choix, rouvrez le menu. **Placer cette fenêtre** propose ensuite les treize placements.

Dans la fenêtre détachée, utilisez **Rattacher**, Alt + R, Alt + Maj + D, la fermeture habituelle ou ramenez le titre dans la barre. Les autres fenêtres restent ouvertes. Le clavier suit le titre à l’ouverture puis au retour. Un champ actif dans la console, une confirmation ou le masquage gardent la priorité. Depuis la console, **Tout réunir** et Alt + R rappellent toutes les fenêtres.

Une section quitte le document principal avec ses contrôles et leurs valeurs. Elle y revient au même emplacement. Les autres vues restent consultables. L’activation d’une section suit son parcours normal. Le cadre détaché ne dispose pas d’une seconde connexion. Le moteur Rust contrôle le geste, la section, le profil et la génération de la session. Une navigation Web arbitraire, un autre pont, les téléchargements et les fenêtres imbriquées sont refusés. Les confirmations réunissent les vues et la navigation distante reste indisponible pendant le détachement.

Les 39 sections peuvent rester détachées en même temps, dans les limites du profil. Détachez-les une par une. Seule la section active reçoit les commandes. Les 15 vues de la mosaïque restent consultables en arrière-plan. Le contenu des autres sections est masqué jusqu’à leur activation. Les fenêtres libres ne sont jamais restaurées automatiquement avec une nouvelle session. La liste de navigation de l’assistant conserve sa limite de 15 sections. Vérifier les essais de `Tests/test-onglets-fenetres.js` et le cycle de vie sur Windows séparément.

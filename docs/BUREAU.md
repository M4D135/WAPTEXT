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

La fonction distincte **Deuxième fenêtre**, désactivée initialement, autorise une projection en lecture seule du parc, de la fiche éligible ou du journal. Un seul cadre secondaire est disponible. L’ouverture d’une autre projection remplace la précédente. Les autres sections se répartissent à l’intérieur de la console. L’ouverture de fenêtres web arbitraires reste bloquée.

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

# Lire le tableau de bord

Le Tableau de bord résume le dernier relevé du parc. Chaque nombre dit son âge, sa source et ce qu’il compte. Un clic mène aux postes concernés. Les tableaux personnalisés et les présentations sont décrits dans [Supervision](SUPERVISION.md).

## Avant la première lecture

Trois étapes s’affichent : le serveur, le mode de connexion, la connexion. Chacune est « Fait », « À faire » ou « Bloqué ». Une étape bloquée donne la cause lue dans la fenêtre de connexion.

Un seul bouton principal suit la situation : **Se connecter**, **Charger le parc** ou **Actualiser**. Pendant la lecture, il attend. Le nombre de lignes déjà reçues s’affiche à côté. Il vient de la réponse du serveur, sans total estimé.

## Savoir si les chiffres sont à jour

Une pastille à côté de « Inventaire WAPT » donne l’état et l’âge du relevé. Un clic ouvre le détail : postes lus, numéro du relevé, heure exacte, serveur, compte, heure à laquelle relire.

| Signe | Texte | Sens |
| --- | --- | --- |
| ✓ | À jour | Relevé de moins de trente minutes |
| ▲ | À relire | Relevé de trente minutes ou plus, en orange |
| ✕ | Dernière lecture en échec | Les chiffres affichés sont ceux d’avant, avec leur âge |
| ○ | Session fermée | Les chiffres restent lisibles, une connexion est nécessaire pour relire |
| – | Aucun relevé | Rien n’a encore été lu |

- **Sous chaque graphique et chaque widget** : son âge et sa source. Le repère orange y apparaît après une heure. Le survol donne l’heure et le périmètre.
- **Postes gérés déclarés** : si le serveur donne ce nombre, une ligne le compare aux postes visibles. L’écart vient le plus souvent des droits du compte WAPT. Le serveur peut aussi avoir limité sa réponse. Sans ce nombre, rien n’est affiché.
- **Voir le travail** : quand une sélection, un lot ou une saisie retient un nouveau relevé, ce bouton y mène. Rien n’est fermé, envoyé ni effacé.
- **Modification non enregistrée** : un rappel dans l’en-tête suit d’une vue à l’autre et ramène au bon endroit.
- **Deux fenêtres ouvertes** : si l’autre a changé les tableaux de Supervision, la console propose **Recharger** ou **Continuer**. Les tableaux de l’autre fenêtre ne sont jamais écrasés sans clic.

## Ouvrir les postes derrière un nombre

Un clic sur une carte, une version, une priorité ou une catégorie de graphique ouvre **Postes** avec le même critère écrit dans la recherche, par exemple `statut:erreur`. Aucun poste n’est coché. Quand un groupe ne s’écrit pas comme une recherche, Postes l’ouvre sous son nom.

Une carte à 0 n’a aucun poste à ouvrir. Une carte à « – » attend une donnée que le relevé ne contient pas. Dans les deux cas, le clic le dit et l’écran ne change pas.

Dans un graphique :

- la **case** garde la catégorie comme filtre du Tableau de bord et de la Supervision ;
- le **nom** ouvre ses postes ;
- **Tout cocher** et **Tout décocher** agissent sur la carte ;
- au clavier, les flèches passent d’une catégorie à l’autre et Entrée ouvre Postes.

## D’où vient ce chiffre ?

Le bouton **ⓘ** à côté de chaque mesure ouvre une définition : ce qui est compté, ce qui est exclu, les filtres qui jouent, ce que fait le clic, l’heure de la lecture. Il existe sur les cartes, les compteurs, les graphiques, la courbe, les priorités et les évolutions. Dans Supervision, « Agrandir » rappelle ce qui est compté.

Chaque widget de **Mes widgets** a aussi son **ⓘ**. Il compte le résultat de sa propre requête, pas le parc. L’heure est celle de la lecture de cette requête, pas celle où vous l’avez épinglée. Son grand chiffre ouvre ses postes. Une catégorie ajoute ou retire son filtre, et **Ouvrir ces postes** mène ensuite à Postes.

Au survol d’un titre de colonne de Postes, la même définition apparaît. Trois colonnes à ne pas confondre :

- **Site métier** : le lieu retenu, selon la règle de votre profil et vos rattachements ;
- **Code du nom** : le code lu dans le nom du poste, sans correction ;
- **Origine du site** : ce qui a décidé du site métier.

## Filtrer et revenir

- **Filtre actif : Centre · 1 026 postes** ou **Filtre inactif**. Le badge donne le nombre de filtres. Un clic ouvre leur liste, avec une croix par critère.
- **Effacer les filtres** : au-delà de deux critères, la liste s’affiche d’abord.
- **Mémoriser** : le filtre devient une [vue de Postes](POSTES.md#les-vues), sous le nom choisi. Les filtres déjà enregistrés ici y sont repris une seule fois.
- **Groupe filtrant** : un bandeau reste visible tant qu’une catégorie est cochée, sur le Tableau de bord et dans Supervision. **Revenir au parc complet** enlève tout.
- Une ligne commune rappelle l’effectif, le filtre partagé et le seuil de contact ancien.

## Graphiques, priorités, évolutions

- **Sites** : tri par nombre, par nom ou par erreurs. **Versions de l’agent** : un site au choix, rappelé dans le titre.
- **Évolution de la session** : six points au plus. Un relevé partiel est marqué, ici et dans les courbes de Supervision. Si le dernier relevé ne donne pas la mesure, le grand chiffre est « – » et les points d’avant restent. **Copier les relevés** place le tableau complet dans le presse-papiers.
- **Priorités** : joignables d’abord ou plus nombreuses d’abord. Un poste peut figurer dans plusieurs lignes. Une ligne affiche « – » quand le relevé ne permet pas de la calculer.
- **Depuis la dernière lecture** : les changements sont regroupés par transition et par site. « Cas unique » signale un poste isolé. Après une réponse partielle ou vide du serveur, un message prévient que des postes apparus ou sortis peuvent manquer. Une fiche sans nom ni UUID sûr a le même effet.
- **Supervision → Présenter** ouvre [l’éditeur de diapositives](SUPERVISION.md#composer-les-diapositives). Revenez à la supervision pour modifier les widgets.

## Couleurs

**Configuration → Réglages et transferts → Couleurs des graphiques** : Palette standard ou Palette accessible. La palette accessible sépare les teintes pour un œil qui confond le rouge et le vert, et donne une forme à chaque catégorie. Les libellés et les valeurs ne changent pas. Le choix s’applique au Tableau de bord, à la Supervision, aux présentations et aux fichiers exportés. Un clic revient à la palette standard.

## Couper ces fonctions

Chaque nouveauté se coupe dans **Configuration → Réglages et transferts → Fonctionnalités** : palette accessible, « Voir le travail », rappel des modifications, âge et provenance des chiffres, étapes avant la connexion, changements depuis la dernière lecture, « Tout cocher », tri des sites et agents par site, copie de la courbe, définitions.

## Limites

- Un champ absent de tout le relevé s’affiche « – », jamais 0. Une exception : sans aucun audit, « Audits en erreur » reste à 0.
- L’âge se calcule avec l’horloge du poste qui exécute la console. Une horloge fausse donne un âge faux.
- **Évolution de la session** couvre jusqu’à 96 relevés dans la fenêtre ouverte. La déconnexion efface cet historique. Dans [Supervision → Tendances](SUIVRE-ET-PRESENTER.md#choisir-ce-qui-reste-sur-le-pc), une option distincte permet de garder sur ce PC un résumé par jour pendant 30, 90 ou 365 jours.
- Le nombre de postes déclarés n’existe que si le serveur l’envoie.
- L’avertissement « autre fenêtre » concerne les tableaux de Supervision, pas les widgets épinglés ni les filtres.
- Les écarts de couleur sont vérifiés par calcul. Un projecteur ou une vision réelle peuvent donner un autre résultat.

## Essayer

**Essayer la démonstration** charge 2 844 postes fictifs dans Supervision : palette, âge des widgets, « Agrandir » et « Présenter » s’y essaient sans rien modifier. Le Tableau de bord et Postes demandent un relevé.

Avec un relevé : cliquez **ⓘ** sur « En erreur », puis le nombre. Postes doit afficher le même effectif, sans case cochée. Cochez un site dans un graphique, ouvrez Supervision, puis **Revenir au parc complet**.

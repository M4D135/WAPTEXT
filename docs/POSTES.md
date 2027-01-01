# Postes : tableau, recherche, vues et aperçu

## Le tableau

Tout le parc tient dans une seule liste. Elle défile dans son cadre : l’en-tête, la recherche et la barre de sélection restent visibles. À côté du nombre de postes, « 120 à 160 sur 2 844 » dit où vous êtes.

- **Défilement continu** ou **25, 50, 100, 250 lignes par page** : le menu à droite de la barre. Les pages gardent leurs boutons habituels.
- **Trier** : un clic sur le titre d’une colonne, un second pour inverser. Les postes sans valeur vont à la fin.
- **Colonnes** : le bouton « Colonnes · 13 sur 32 » affiche, masque et déplace. Sept jeux prêts : Essentiel, Réseau, Sites, Système et inventaire, Matériel, Windows, Tout. Les deux derniers ajoutés se remplissent avec le [relevé étendu](CONNAITRE-LE-PARC.md#le-relevé-étendu). Tirez le bord d’un titre pour changer sa largeur.
- **Grouper** par site, unité ou modèle, depuis le même panneau. Un groupe se replie sans filtrer. Sa case coche tout le groupe.
- **Copier, exporter en CSV, imprimer** : les trois icônes de la barre. Elles suivent les colonnes et l’ordre affichés. Des postes cochés réduisent la sortie à ces postes. Un fichier existant n’est jamais écrasé. **Imprimer** ouvre d’abord un aperçu avec le nombre de pages, voir [Imprimer](CONSOLE.md#imprimer).
- **Barre de sélection** : postes cochés, joignables, hors ligne, inconnus.
- **Cible** : quand un poste est visé dans le bandeau du haut, « Cible · NOM », à côté de la date du relevé, le retrouve et le place au milieu. Rien n’est coché.

Dans une fenêtre étroite, certains boutons ne gardent que leur icône. Leur nom s’affiche au survol.

Colonnes, ordre, largeurs, tri, groupe et lignes par page reviennent au lancement suivant. Aucune donnée du relevé n’est gardée avec eux.

### Au clavier

| Touche | Effet |
| --- | --- |
| Flèche bas depuis la recherche | Entrer dans la liste |
| Haut, bas, Page, Début, Fin | Changer de ligne |
| Espace, Maj + haut ou bas | Cocher, cocher en continu |
| Entrée | Ouvrir la fiche |
| Flèche droite, flèche gauche ou Échap | Ouvrir, fermer l’aperçu |
| Ctrl + A, Ctrl + C | Tout cocher, copier les lignes |
| Maj + F10 | Menu de la ligne, ou filtre de la colonne dans l’en-tête |
| Alt + flèches sur un titre | Déplacer la colonne. Avec Maj, changer sa largeur |

La ligne courante porte un trait bleu à gauche. Un clic droit la désigne aussi. Après un menu, une copie ou une actualisation, les flèches repartent du même poste.

## La recherche

Une seule barre. Ce que vous tapez, les menus, les filtres de colonne et les vues écrivent tous dans le même texte.

- **Une pastille par critère**, sous la barre, avec le nombre de postes qu’il garde seul. La croix le retire. Un clic sur la pastille l’ouvre pour la corriger. L’infobulle dit combien de postes reviendraient sans lui.
- **Recherche guidée** : des exemples à cliquer, chacun avec son nombre dans la liste actuelle.
- **Filtre précédent** revient en arrière, un filtre à la fois. Les cases cochées ne changent pas.
- **Rien ne correspond** : l’écran propose de retirer un seul critère et dit combien de postes reviennent.

| À taper | Résultat |
| --- | --- |
| `site:AA\|BB` | Deux sites |
| `-connexion:joignable` | Tout sauf joignable |
| `contact:>30j` | Sans contact depuis plus de 30 jours |
| `ip:10.1.0.0/16` ou `ip:10.1.` | Un réseau, ou un début d’adresse |
| `ip:[inhabituelle]` | Adresse hors du réseau le plus fréquent du site, d’après le relevé affiché |
| `ip:automatique` | Adresse 169.254 que Windows s’est donnée |
| `utilisateur:[conflit]` | Comptes différents selon le relevé |
| `inventaire:[absent]` | Champ non renseigné. `[present]` fait l’inverse |
| `agent:[retard]` | Agent plus ancien que la version la plus récente du relevé |
| `ecart:[present]` | Le nom et l’unité ne désignent pas le même site |

Quand aucun poste n’a de valeur pour un champ, c’est que le relevé ne l’a pas transmis. La recherche le dit et le nombre reste « – », jamais zéro.

Disque, redémarrage, groupes WAPT et groupes AD demandent le relevé étendu. Tant qu’il n’est pas lu, la recherche le dit et ne donne aucun nombre. `logiciel:` attend de même la liste des logiciels du parc.

Un poste que ces lectures n’ont pas mesuré ne prouve rien : il n’entre ni dans `groupe:base`, ni dans `-groupe:base`. `groupe:[absent]` le retrouve.

## Les vues

La ligne sous la recherche réunit les raccourcis, avec leur nombre de postes recompté sur le relevé affiché.

- **Sept vues fournies** : Erreurs joignables, Contact ancien, Agent en retard, Sans inventaire, Disque presque plein, Redémarrage en attente, Écarts de site. Les vues qui dépendent du relevé étendu affichent « – » tant qu’il manque, puis la date de ses mesures.
- **Enregistrer la vue** garde la recherche et, au choix, les colonnes, le tri et la taille de page. Vingt vues au plus, avec une recherche de mille caractères au plus. Le même nom demande de remplacer : les majuscules ne comptent pas, les accents si. Supprimer demande confirmation.
- **Filtres du tableau de bord** : ceux que vous aviez enregistrés deviennent des vues ici, une seule fois. Une vue supprimée ne revient pas. Le tableau de bord enregistre maintenant ses filtres dans Postes.
- **Un clic** applique la vue, un second la quitte et rend vos colonnes. Retirer un de ses critères la quitte aussi.
- **Au lancement**, un bandeau propose la dernière vue. Il ne l’applique pas tout seul.
- **Favoris** : clic droit → Ajouter aux favoris, ou l’étoile de l’aperçu. Ils restent en haut de la liste pendant la session et se retrouvent après une actualisation. Le bouton « Favoris » n’affiche qu’eux, sans toucher aux cases. Un favori retiré quitte cette liste. Un poste sans UUID sûr ne peut pas devenir favori.
- **À recontacter** : postes hors ligne, sans contact depuis 7, 30 ou 90 jours, dont l’inventaire manque ou est aussi ancien. Une colonne « Motif » l’explique pour chaque poste. Trier par motif ne remplace pas votre tri : il revient avec la fin de la vue. Si le relevé ne donne aucun inventaire, le nombre reste « – ». Rien n’est coché.

Les vues restent dans votre profil Windows, même avec la version portable, car une recherche peut citer un poste ou un compte. Elles ne partent dans aucun export de configuration. Elles ne contiennent aucun résultat.

## L’aperçu

Flèche droite sur une ligne, ou l’icône du volet dans la barre. Connexion, dernier contact, état, utilisateur, site, adresse, système, agent, inventaire et UUID, avec la date du relevé. Rien n’est redemandé au serveur ni au poste.

- Haut et bas changent de poste. Entrée ouvre la fiche. Échap ferme.
- Quand l’aperçu est ouvert, un clic sur la ligne la montre. Un clic sur le nom ou un double-clic ouvre la fiche.
- **Outils** ouvre le menu du clic droit pour ce poste, sans quitter la liste. L’icône à côté copie sa référence.
- Tirez le bord gauche pour l’élargir. La largeur est retenue. Sur une petite fenêtre, il se replie, puis s’ouvre par-dessus la liste à la demande.

## Au quotidien

- **Importer des noms** : chaque entrée refusée donne sa ligne et son motif. « Ligne 4 » la montre dans la source. Chaque case porte un exemple et recalcule le bilan. Une liste que la console ne peut pas lire donne sa raison, sans bilan.
- **Sans identifiant** : le bandeau nomme les postes et ouvre leur fiche.
- **Clic droit** : nom, site, connexion et compte en tête, puis Récemment utilisés, Lecture, Modification, Danger. Les comptes, groupes, unités, sites et paquets ont aussi leur [clic droit](CONSOLE.md#clic-droit-partout).
- **Copier la référence**, au clic droit, dans l’aperçu et dans la fiche : « Nom · UUID · Site AA ». Un UUID absent ou partagé devient « UUID à vérifier ».
- **L’œil barré** masque adresses et utilisateurs dans la liste, l’aperçu, la copie, le CSV et l’impression. Une mention reste affichée. La recherche les trouve encore.
- **Pleine largeur** dans Postes, Tableau de bord, Supervision et Sites et carte. Filtres, tri et sélection restent. Le choix vaut pour la session.
- **Bandeau du haut** : le nom du poste visé reste lisible, quelle que soit la largeur de la fenêtre. Quand la place manque, son adresse, le rappel « Ctrl K » et un long nom de compte cèdent d’abord.

## Réglages

Configuration → Fonctionnalités : colonnes et groupes, copie, export CSV, impression, vues, à recontacter, favoris, aperçu, masquage, référence, actions récentes, pleine largeur. Une fonction coupée disparaît de l’écran, du clic droit et des raccourcis. Sans « colonnes et groupes », vos colonnes restent comme elles sont et se trient encore.

## Limites

- Un favori et un masquage ne durent que la session.
- Le réseau habituel d’un site vient du relevé affiché. Un site de moins de cinq postes avec une adresse n’en a pas.
- L’export CSV s’arrête à 20 000 lignes.

## L’essayer sans parc

Les suites `test-postes-tableau`, `test-postes-recherche`, `test-vues`, `test-apercu` et `test-postes-confort` rejouent ces parcours sur 2 844 postes fictifs, et `bench-postes.js` mesure 10 000 postes.

## Bureau de travail · branche expérimentale

[Menus, inventaire et répartition des onglets](BUREAU.md). Les vues partagent la sélection et les contrôles de la console. Une seule fenêtre Windows secondaire en lecture seule reste disponible.

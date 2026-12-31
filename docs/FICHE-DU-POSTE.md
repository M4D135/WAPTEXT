# Fiche du poste, notes et remplacement

Voir aussi [Ctrl + K et les liens](RECHERCHE-ET-LIENS.md), [la vue Postes](POSTES.md) et [le tableau de bord](TABLEAU-DE-BORD.md).

## Une seule fiche par poste

Ouvrez un poste depuis Postes, le tableau de bord, Ctrl K ou la barre du haut. Son nom devient le titre de la page.

- **Sous le titre**, le nom court, le nom DNS et l’UUID se copient en un clic. Un UUID absent, invalide ou partagé ne se copie pas : la raison s’affiche.
- **Le bandeau** donne la joignabilité, le dernier contact, l’état des paquets et l’utilisateur. L’étiquette et le rappel d’une note s’y ajoutent.
- **Les flèches** en haut à droite passent au poste précédent ou suivant du relevé, par ordre de nom. Au clavier : Alt + flèche haut ou bas.
- **Ping, Partage C$, Ticket et Intervenir** restent visibles quand la page défile. **Intervenir** réunit toutes les actions du poste. Une action impossible reste affichée, grisée, avec sa raison.

Les onglets : Résumé, Paquets, File et journaux, Matériel, Logiciels, Windows Update, Annuaire, Utilisateurs, Historique. Chacun garde sa date de lecture. Une donnée absente s’affiche « – », jamais 0. **Relire** garde le filtre et le tri de la liste. Dans la barre d’onglets, les flèches, Début et Fin se déplacent et Entrée ouvre.

**Historique** remet dans l’ordre ce que la console a déjà lu pour ce poste : contact, inventaire, paquets, correctifs, modification dans l’annuaire et changements depuis le relevé précédent. Chaque ligne donne son heure et sa source. **Compléter les lectures** ajoute ce qui manque. Des dates proches ne prouvent pas une cause.

Deux fiches au même nom DNS n’en ouvrent aucune : la fiche renvoie à Postes pour les départager. Un nom absent de WAPT garde Ping, Partage C$ et les actions qui n’ont besoin que du nom.

## Ce qui cloche

Le Résumé commence par **À regarder**, du plus grave au moins grave. Chaque ligne donne l’état (grave, à vérifier, à savoir, vérifié ou inconnu), la valeur, sa source et sa date. Le premier motif grave propose le geste suivant : le bouton ouvre l’outil avec ce poste. Rien n’est lancé.

**Autres contrôles** montre les règles une par une, sans note globale. **Compléter les contrôles** lit l’inventaire, Windows Update et les paquets sur le serveur WAPT, sans contacter le poste.

**WAPT et annuaire** compare le nom, l’unité, le système, l’activation et la date de modification. L’annuaire se lit sur demande, pour ce seul poste.

Au-delà de 24 heures sans contact, le contrôle le signale. Au-delà de 30 jours, il passe dans À regarder. Un inventaire plus vieux d’un jour que le dernier contact y passe aussi : le poste a répondu depuis sans l’envoyer. Une date dans le futur se signale de la même façon.

Windows Update distingue en attente, installé et inconnu. Une liste vide se dit « Aucun correctif communiqué par WAPT », pas « rien en attente ». WAPT ne dit pas si un redémarrage est attendu : la fiche donne la date du dernier démarrage.

La carte mère vient du bouton **WMI et DMI · WAPT**, dans Matériel. Les autres tuiles viennent de l’inventaire.

## Note pour ticket

**Ticket**, dans le bandeau, ouvre un aperçu : état WAPT avec l’heure du relevé, dernier contact, fiche de l’annuaire et état du service s’ils ont été lus. Les deux derniers se lisent depuis cette fenêtre, qui affiche aussi un refus. Les six cases sont décochées à chaque ouverture : nom du poste, utilisateur, adresse IP, UUID, unité et détail du contrôle. Ce qui n’est pas inclus est rappelé sous l’aperçu. Un UUID partagé ou invalide porte la mention « à vérifier ».

La note dit si le nom, l’unité et le système sont les mêmes dans WAPT et dans l’annuaire, sans donner la valeur. **Copier la note** met le texte dans le presse-papiers. Rien n’est envoyé ailleurs.

## À traiter : notes, étiquettes et rappels

**Intervenir → Note et rappel…** sur un poste, ou **Note et rappel…** sur un compte ou un ordinateur de l’Explorateur AD. Remplissez au moins un des trois champs : le texte, l’étiquette (en prêt, en réparation, en stock, à suivre) ou la date de rappel.

- **Parc → À traiter** réunit les postes et les comptes. Un clic sur une ligne ouvre la fiche. Rien n’est coché, rien n’est envoyé.
- **Rappels échus** : un bandeau les annonce à l’ouverture. « Plus tard » le masque jusqu’au lendemain, ou jusqu’à la prochaine ouverture de la console.
- **Reporter** ouvre la note sur sa date de rappel. Rien ne change avant **Enregistrer**. **Clore** efface la note, l’étiquette et le rappel, après confirmation.
- **Postes silencieux** compte les postes sans contact depuis 7, 30 ou 90 jours et peut retirer ceux qui sont en prêt, en réparation ou en stock. Un poste sans date de contact est compté à part. Le bouton ouvre les autres dans Postes, sans les cocher.
- **Exporter la sélection…** ne prend que les lignes cochées. L’aperçu montre le texte exact avant la copie ou le fichier CSV.

Les notes restent dans le profil Windows de ce PC, séparées par serveur et par compte WAPT. Rien n’est écrit dans WAPT ni dans l’annuaire, donc le mode Lecture seule les laisse passer. Si deux fenêtres modifient la même note, la seconde est refusée et les deux versions s’affichent. Rien n’est écrasé en silence.

Un ordinateur de l’annuaire reconnu sans ambiguïté dans WAPT partage la note de sa fiche de poste. Une note prise avant son arrivée dans WAPT reste sur sa fiche de l’annuaire et dans À traiter.

Si deux fiches du parc portent le même UUID, la note ne s’affiche sur aucune des deux. Elle reste dans À traiter, qui le signale.

## Remplacer un poste

1. Ouvrez la fiche de l’**ancien** poste, puis **Intervenir → Remplacer par…**
2. Dans Postes, cochez le nouveau, et lui seul. Le bandeau rappelle son nom DNS et son UUID : deux postes peuvent porter le même nom court. **Comparer** reste grisé, avec la raison, si l’UUID est douteux ou si le nom DNS existe en double.
3. **Ce qui reste à faire** donne quatre points : unité, groupes, paquets, logiciels sans paquet WAPT. Chaque bouton ouvre l’écran habituel avec le nouveau poste pour cible :
   - l’unité dans Rangement OU, avec l’unité de l’ancien poste en filtre ;
   - les groupes dans l’Explorateur AD ;
   - un paquet à la fois dans Actions à distance, pour l’installer ou l’auditer ;
   - un logiciel dans le Dépôt, avec un mot de son nom.
4. La **Comparaison** met les deux postes côte à côte. « Écarts seulement » se décoche.

Un bandeau permet de revenir à la comparaison depuis les autres écrans. Rien ne se copie et rien ne part sans les confirmations habituelles. Aucune étape ne vise l’ancien poste. Si d’autres postes sont cochés, la sélection n’est pas remplacée : il faut d’abord la vider.

Une liste non lue est dite « Non lu ». Une liste vide ou partielle le dit, et une absence n’y est qu’un indice : l’étape ne passe jamais à « Rien à faire ».

## Réglages

Configuration → Réglages et transferts → Fonctionnalités : **À traiter** et **Remplacer un poste** se coupent comme les autres fonctions, y compris dans Ctrl K, Intervenir et les fiches. L’export CSV des notes suit « Export d’un tableau en CSV ».

## Limites

- Les lectures WMI, le service et l’annuaire réels sont à essayer sur un poste de recette.
- La comparaison des groupes porte sur les groupes directs lus dans la fiche de l’ordinateur.
- Les notes ne se synchronisent pas entre deux PC ni entre deux comptes Windows.
- Le mot proposé pour chercher un paquet dans le Dépôt est une aide : il se corrige à la main.

## Rejouer sans serveur

Dans `Tests/`, trois essais rejouent ces parcours dans la page assemblée, sur un parc et un annuaire fictifs : `test-onglets.js` (fiche, constats et ticket), `test-carnet.js` (notes et rappels) et `test-remplacement.js`. `test-constats.js`, `test-note.js` et `test-remplacer.js` vérifient les règles seules, avec Node.

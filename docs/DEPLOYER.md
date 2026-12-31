# Déployer sans surprise

Contrôler avant l’envoi, avancer par vagues, reprendre après une coupure et comprendre un échec. Rien ne part vers les postes sans une préparation, une confirmation et une relecture.

Une donnée non lue s’affiche « Inconnu » ou « – ». Elle n’est jamais comptée comme bonne, ni comme zéro.

| Je veux… | Où cliquer |
| --- | --- |
| Savoir si mon envoi peut partir | Actions à distance ou Lots et vagues → **Avant l’envoi** |
| Retirer du lot les postes en erreur | Postes, panneau de la sélection → **Contrôle de la sélection** |
| Choisir un pilote | Même panneau → **Proposer un pilote** |
| Écarter un poste pour la session | Clic droit → **Mettre de côté…** |
| Voir les vagues avant de les créer | **Lots et vagues**, sous le formulaire |
| Reprendre demain une campagne commencée | Simulation → **Garder pour plus tard** |
| Décider à partir de combien d’échecs s’arrêter | Lots et vagues → **Règle de passage** |
| Vérifier que les postes ont les paquets prévus | Dépôt privé → **Profils de paquets** |
| Savoir où en est un paquet | Dépôt privé → **Fiche du paquet** |
| Trouver un paquet cassé dans le dépôt | Dépôt privé → **Contrôler le dépôt** |
| Revenir à la version d’avant | Fiche du paquet → **Revenir à la version d’avant** |
| Préparer un lot sans quitter Postes | Clic droit → **Ajouter un paquet au panier…** |
| Voir tous les paquets en échec | Suivi → **Erreurs** |
| Comprendre une file qui n’avance plus | File du poste → **Vérifier la file** |
| Annuler une tâche | File du poste → **Annuler cette tâche…** (coupé au départ) |

Le pas à pas d’une campagne et les reçus d’envoi sont dans [Panier d’installation et vagues](CAMPAGNES.md). La lecture d’une file et des journaux est dans [Suivre un paquet](SUIVI-REQUETES.md).

## Un seul écran

**Déploiement** réunit trois onglets : **Lots et vagues**, **Actions à distance** et **Suivi**. Le panier et la sélection ne bougent pas quand vous passez de l’un à l’autre. Un bandeau garde en vue les postes du parc, de la vue, cochés, masqués et éligibles, avec le panier. Un clic sur un nombre ouvre ses postes.

Après un envoi, l’écran passe sur **Suivi** : le résultat en haut, puis les reçus à vérifier, puis le journal. Si la réponse du serveur s’est perdue, l’écran ne change pas et rien n’est renvoyé. Un onglet coupé dans les réglages laisse sa place au premier onglet permis.

### Préparer un lot depuis Postes

| Geste | À la souris | Au clavier, sur la ligne |
| --- | --- | --- |
| Ajouter un paquet au panier | Clic droit, **Ajouter un paquet au panier…** | Maj + F10, même commande |
| Cocher le poste et ouvrir Lots et vagues | Glisser la ligne sur le bouton **Lot** de l’en-tête | Maj + F10, **Cocher et ouvrir Lots et vagues** |

Rien n’est envoyé par ces gestes. Un glisser abandonné ne change rien. Le menu affiche le lot et les envois à suivre, par exemple « Lot 4 · Suivi 1 ». Un nombre inconnu n’est pas affiché.

## Un seul contrôle avant l’envoi

La carte **Avant l’envoi** se trouve dans **Actions à distance**. Dans **Lots et vagues**, elle se place au-dessus du panier dès qu’il contient un paquet. **Contrôler avant l’envoi** lit le client WAPT de ce PC, le certificat de signature et le dépôt. Rien n’est envoyé.

| Point | D’où il vient |
| --- | --- |
| Présence au dépôt, dépendances et conflits | Dépôt relu par le contrôle. La version et l’heure de lecture s’affichent |
| Sélection, dernier contact | Relevé du parc affiché |
| Place libre, redémarrage en attente | [Relevé étendu](CONNAITRE-LE-PARC.md#le-relevé-étendu), avec son propre bouton |
| Client WAPT, certificat | Ce PC |

Chaque point répond **Prêt**, **À vérifier** ou **Inconnu**. Aucun poste n’est retiré de la sélection. **Voir n postes** ouvre ceux qui sont concernés et garde les cases cochées.

La fenêtre de confirmation d’une installation donne la version vue au dépôt et ce que l’agent ajoutera. Au clic sur **Confirmer l’envoi**, le dépôt est relu. S’il a changé ou ne répond plus, la demande se ferme et rien n’est envoyé.

## Nettoyer la sélection

Dans **Postes**, le panneau de la sélection compte les postes par motif. Un clic sur un motif montre les postes concernés.

- **Retirer les erreurs**, **les identités à vérifier**, **les inventaires incomplets** : le nombre est écrit sur le bouton. **Annuler** rend la sélection d’avant.
- **Proposer un pilote** : un poste joignable par site, pris dans les résultats affichés. Les sites sans candidat sont nommés. Rien n’est coché avant **Cocher ces postes**.
- **Contrôle par site** : cochés, joignables, erreurs, UUID à vérifier et éligibles.
- **Mettre de côté…** : une raison est demandée. Les vagues, les campagnes et les envois écartent ce poste jusqu’à la fin de la session. **Rendre aux lots** le remet. Rien n’est écrit sur le serveur ni sur ce PC.

Un poste hors ligne est écarté des vagues avec « Joignables uniquement ». Un envoi direct le vise quand même.

## Voir les vagues avant de les créer

Dans **Lots et vagues**, la répartition suit chaque réglage : pilote, nombre de vagues, plus grande vague, dernière vague. **Répartition par site** donne le détail.

- **Un poste par site** garde le premier poste joignable de chaque site.
- **Correctif urgent** prépare un pilote de cinq postes joignables, sites mélangés. Aucun envoi.

## Garder une campagne et la reprendre

Après **Simuler la campagne**, **Garder pour plus tard** enregistre le panier, les réglages, la règle de passage et l’identité des postes, chiffrés dans le profil Windows. Rien n’est envoyé quand la console est fermée.

À la session suivante, **Campagne à reprendre** s’affiche dans **Lots et vagues**. **Reprendre** relit le parc, vérifie chaque identité et refait la simulation.

| Ce qui a changé | Ce que fait WAPTEXT |
| --- | --- |
| Rien | La campagne revient à son étape. Chaque étape passée est relue dans WAPT |
| Un poste est absent, renommé, ou son identité est partagée | Il sort du lot, son nom et la raison s’affichent. La campagne recommence à la première étape |
| Une version du dépôt, les vagues ou un réglage | La campagne recommence à la première étape |

Les reçus d’envoi restent dans tous les cas et chaque étape demande une nouvelle confirmation. Après une réponse perdue, l’issue reste inconnue. Une seule campagne est gardée par serveur et par compte. **Effacer** la retire sans toucher aux demandes déjà envoyées.

## Passer d’une vague à l’autre

La carte **Règle de passage** se règle avant la simulation.

- **Échecs tolérés** : de 0 à 50 % des postes de l’étape. Au-dessus, WAPTEXT demande une décision. Une issue inconnue en demande toujours une.
- **Attendre un audit réussi du pilote** : la première vague attend un audit réussi, fait après l’installation. Si le paquet n’a pas d’audit, refaites la simulation sans cette option.
- **Préparer seulement dans une plage horaire** : heures et jours, à l’heure du PC. Hors plage, la préparation et l’envoi sont refusés, et la prochaine ouverture est donnée.

Le tableau de contrôle donne un verdict par poste : Conforme, En erreur, En cours ou Inconnu.

- **Poursuivre** laisse de côté les postes en erreur ou inconnus. **S’arrêter** bloque toute préparation. Les deux choix sont écrits dans le journal des interventions.
- **Reprendre**, sur la ligne d’un poste en échec, le remet en « Non envoyée ». Il faut ensuite préparer et confirmer. Une issue inconnue ne se reprend jamais.

## Modèles de campagne et profils de paquets

**Enregistrer comme modèle** garde les paquets dans l’ordre, les vagues et la règle de passage. **Utiliser ce modèle** relit le catalogue, préremplit l’écran et signale les paquets absents. Vingt modèles au plus.

Dans **Dépôt privé**, un profil liste les paquets qu’un poste doit avoir, un par ligne :

```
outil-bureau 2.1-3
outil-reseau = 1.4
outil-son
```

Une version seule accepte celle-ci ou une plus récente. Le signe `=` demande exactement celle-ci. Sans version, la présence suffit. Des sites peuvent être exclus.

**Comparer au parc** lit WAPT paquet par paquet et n’installe rien. Un poste dont la lecture est incomplète est « Inconnu », jamais « Absent ». **Préparer un lot depuis le profil** ouvre Postes sur les seuls écarts et met les paquets au panier.

Modèles et profils suivent le fichier maître exporté. Ils ne contiennent aucun nom de poste.

## Le compte rendu

Trois nombres séparés, qui ne prouvent pas la même chose :

- **Demandes acceptées** : WAPT a pris la demande.
- **Installations OK relues** : la version a été relue sur le poste.
- **Audits OK relus** : un audit réussi, fait après l’installation. Sans aucun audit lu, l’écran dit « Audit non relu ».

**Compte rendu**, dans Lots et vagues, réunit périmètre, vagues, résultats, échecs par cause, sites et durée. **Lire les causes** ouvre le journal des postes en échec, vingt au plus par clic. L’export CSV contient les identifiants des postes : gardez-le privé. L’export HTML ne contient que des nombres.

**Copier le résumé**, dans **Suivi**, montre le texte avant la copie. Les noms de postes n’y sont que si vous cochez la case.

## La fiche d’un paquet

Dans **Dépôt privé**, chargez le dépôt puis cliquez sur un paquet. La recherche rapide et le clic droit proposent aussi **Fiche du paquet**.

| Partie | Ce qu’elle donne |
| --- | --- |
| Compteurs | Postes à jour, en retard, en erreur, sur une version plus récente, inconnus |
| Versions | Chaque version : maturité, architecture, postes, état, causes, signataire |
| Postes par site | Les mêmes compteurs site par site, les retardataires en premier |
| Dépend de, Demandé par, Conflits | Les paquets liés, avec ce qui manque au dépôt |
| Effet d’une nouvelle version, effet d’un retrait | Ce que WAPT ferait d’après le dépôt et les postes lus |

Un nombre ouvre ses postes dans **Postes**, sans en cocher aucun. « En retard » se mesure contre la version la plus récente que le poste peut recevoir, à architecture et langue égales.

**Suivre cette version** demande un accord, puis ouvre le suivi de déploiement. Une seule version est suivie, jusqu’à la fin de la session.

## Contrôler le dépôt

**Contrôler le dépôt** lit tout le catalogue et les versions installées. Rien n’est supprimé ni approuvé.

| État | Sens |
| --- | --- |
| Prêt | Rien à signaler |
| À vérifier | Maturité autre que PROD, version ou dépendance illisible, dépendance d’une autre architecture, signataire non approuvé ou inconnu |
| Bloqué | Dépendance absente du dépôt, dépendances qui se contredisent, dépendance elle-même bloquée |

La cause est écrite sur la ligne. La simulation d’une campagne refuse un paquet Bloqué et reprend cette cause.

Trois listes complètent le contrôle : **Absents du dépôt**, **Jamais installées** et **Signataires**. Un signataire est comparé aux certificats approuvés du serveur par son empreinte entière. Si votre compte ne peut pas les lire, l’état est « Non comparé ».

**Examiner un fichier .wapt…**, en haut de l’**Atelier de paquets**, lit une archive et la compare au dépôt. Rien n’est installé ni publié.

## Revenir à la version d’avant

WAPT installe toujours la version la plus récente du dépôt. Un retour demande donc cet ordre.

1. Retirez la version récente du dépôt, avec votre outil habituel. WAPTEXT ne le fait pas.
2. Relisez la fiche du paquet. Pour chaque poste, elle montre la version vue avant l’envoi et la version actuelle.
3. Cochez les postes, puis **Préparer la désinstallation**. Saisissez le nombre de postes pour envoyer.
4. Attendez la fin des tâches, puis **Relire l’issue**.
5. Quand le poste est « Retiré et vérifié », cochez-le et utilisez **Préparer la réinstallation**.

- Seuls les envois faits depuis ce PC, avec le même compte et le même serveur, dans les trente derniers jours, ont une version d’avant.
- Un poste où un autre paquet dépend de celui-ci est refusé : WAPT retirerait aussi cet autre paquet.
- Vingt postes au plus par préparation. Rien ne s’enchaîne ni ne se renvoie tout seul.

## Comprendre un échec

Dans **Suivi**, l’onglet **Erreurs** réunit les paquets en échec. **Lire les erreurs du parc** interroge le serveur, puis lit le journal gardé pour chaque poste en erreur. Rien ne part vers les postes.

| Colonne | Ce qu’elle dit |
| --- | --- |
| Cause probable | Lue dans le journal. « À confirmer » quand il ne suffit pas, « Journal non lu » tant qu’il manque |
| Postes | Nombre de postes pour ce paquet et cette cause |
| Première et dernière erreur | Dates données par WAPT |
| Solution notée | Votre note pour ce paquet et cette cause, gardée sur ce PC |

La ligne orange compte ce qui manque : postes non lus, journaux incomplets, réponse coupée. **Lire les causes restantes** reprend la suite, par 500 postes au plus.

Sous une demande refusée ou sans confirmation, **Que vérifier** propose trois points et ouvre l’écran utile. **Copier le diagnostic…** montre le texte avant de toucher au presse-papiers. L’identifiant et l’adresse sont décochés.

## Une file qui n’avance plus

Le bandeau **File gelée probable** apparaît dans deux cas : une tâche en cours depuis trente minutes, ou aucun progrès entre des lectures espacées de dix minutes. C’est un constat à vérifier : une longue installation peut aussi le déclencher.

**Vérifier la file** relit six points : poste joignable, contact, service, file, paquet au catalogue, client WAPT de ce PC. Chaque ligne dit OK, Non ou Inconnu. Aucun de ces boutons ne vide la file. **Débloquer…** garde son propre écran et sa confirmation.

### Avec un serveur WAPT 2.7

Le serveur 2.7 ne relaie plus la réponse de l’agent. La console affiche donc :

| Affichage | Sens |
| --- | --- |
| Transmise à l’agent | Le serveur a remis la demande au poste. Le résultat se lit dans la file |
| Sans confirmation du serveur | Le poste n’est probablement pas relié |
| Reçue par le poste | La file du poste, relue une fois, contient cette demande |

Un agent 2.7 peut refuser une lecture non signée. Ouvrez alors la file du poste et cochez **Signer les lectures de file**.

### Annuler une tâche

Coupé au départ. Activez **Annuler une tâche de l’agent** dans **Réglages**, **Fonctionnalités**. Il faut un certificat personnel utilisable sans mot de passe et le droit WAPT d’agir sur les postes.

La confirmation donne le poste, le numéro, le type et le paquet s’il est connu. La console relit la file, envoie une seule demande signée, puis relit la file. « Annulée » s’affiche seulement si la file relue le montre. Une installation interrompue peut laisser le logiciel incomplet.

## Réinstaller avec WADS

Après **Consulter WADS**, trois points s’affichent avant la préparation.

- **Image ISO** : elle doit avoir été examinée pendant la session, dans « Supports de déploiement ». Sinon, la préparation est bloquée.
- **Démarrage WinPE** : présent, absent ou non lu. Son absence avertit sans bloquer.
- **Adresses MAC** : **Voir n postes dans Postes** ouvre ceux à corriger.

Après l’annulation d’une attente, **Relire et comparer** classe chaque poste : attente retirée, toujours en attente ou inconnu. Aucune annulation ne part toute seule.

## Réglages

Chaque fonction se coupe dans **Configuration → Réglages et transferts → Fonctionnalités**, rubriques Déploiement et Serveur WAPT. Couper « Contrôle avant l’envoi » supprime aussi la relecture du dépôt à la confirmation d’un envoi direct. Couper « Retour à la version d’avant » arrête la mémorisation des versions. Une action coupée est aussi refusée par le programme, pas seulement cachée dans la page.

## Limites

- Le contrôle lit la version la plus récente de chaque paquet. Une dépendance limitée à une ancienne version reste « À vérifier ».
- L’agent peut suivre un autre dépôt que celui du serveur. Une dépendance absente avertit donc un envoi direct sans le bloquer. Une campagne refuse le paquet.
- Une cause d’échec reste probable. Seul le journal du poste fait foi.
- La raison d’inéligibilité ne dit pas si votre compte a le droit d’agir sur le poste.

## Essais à faire sur un serveur de recette

Tout ce guide a été éprouvé sur un serveur WAPT fictif. À vérifier sur un vrai serveur, avec des postes de test :

- l’état et la date du dernier audit d’un paquet ;
- la file d’un agent 2.7, avec et sans signature ;
- l’annulation d’une tâche en attente puis en cours ;
- un retour à la version d’avant, du retrait à la réinstallation ;
- la comparaison des signataires avec les certificats approuvés du serveur ;
- la réponse de WADS sur WinPE et le nom des images.

# Agir sur un poste

Tout se trouve dans **Boîte à outils → Agir sur le poste**, pour le poste affiché en haut de la fenêtre. Les mêmes gestes s’ouvrent par un clic droit sur un poste, par **Intervenir** dans sa fiche et par **Ctrl + K**.

Chaque bouton commence par lire. Une modification montre toujours la cible et l’effet, attend votre accord, puis relit le poste. Annuler ne fait rien. Un résultat incertain n’est jamais renvoyé tout seul.

- Une lecture porte son heure. Au-delà de dix minutes, elle est marquée « ancien ».
- Une lecture refusée ou absente s’affiche « – » ou « Inconnu ». Elle n’est jamais présentée comme bonne.
- Changer de poste efface ce qui est affiché.
- Après trois lectures Windows manquées de suite, l’écran propose le partage C$ ou le dernier relevé WAPT.

| Je veux… | Où cliquer |
| --- | --- |
| Faire le tour d’un poste en une lecture | Contrôle rapide |
| Relancer Windows Update, l’horloge ou le spouleur | Services Windows |
| Savoir si l’agent répond vraiment à WAPT | Agent WAPT → Maintenance → Vérifier l’agent dans WAPT |
| Annoncer un redémarrage et pouvoir l’annuler | Redémarrage → Prévenir puis redémarrer |
| Voir les sessions avant une intervention, écrire ou en fermer une | Sessions ouvertes |
| Relancer un service sur dix postes | Postes : cocher, puis Service ou sessions… |
| Comprendre ce qui s’est passé sur un poste | Onglet Historique de sa fiche |
| Contrôler l’antivirus, le chiffrement et le pare-feu | Protection |
| Allumer un poste éteint | Réveiller le poste |
| Ouvrir un Bureau à distance | Bureau à distance |
| Vérifier le lien avec le domaine | Approbation du domaine |
| Voir qui est administrateur du poste | Administrateurs locaux |
| Savoir quelles stratégies sont vraiment appliquées | Stratégies appliquées |
| Tester la connexion de vingt postes | Postes : cocher, puis Tester la connexion |
| Retirer la fiche d’un poste disparu | Retirer la fiche, éteint au départ |

## Lire un poste

### Contrôle rapide

Un bouton lit six points, toujours dans le même ordre.

| Point | À vérifier | En défaut |
| --- | --- | --- |
| Réponse au ping | Le nom existe, le poste ne répond pas | Nom introuvable |
| Service WAPT | En transition, ou désactivé mais en cours | Arrêté ou introuvable |
| Disques | Un autre volume sous 10 Gio ou 10 % libres | Le disque système sous 10 Gio ou 10 % libres |
| Mémoire | Moins de 10 % libres | |
| Horloge | Plus d’une minute d’écart avec ce PC | Plus de cinq minutes |
| Dernier démarrage | Trente jours ou plus | |

- Un second contrôle garde la lecture précédente à côté et marque ce qui a changé.
- Un poste du même modèle, déjà lu et sans défaut, sert de référence dans la dernière colonne.
- **Vérifié** ou **À revoir** marque le poste jusqu’à la fermeture de la fenêtre ou un changement de compte Windows.
- **Copier pour un ticket** ne met pas l’adresse IP, sauf si vous cochez la case.
- Si Windows refuse toutes ses lectures et qu’une adresse inconnue de l’inventaire WAPT répond au ping, l’écran et le ticket le disent. C’est peut-être un autre poste.

### Protection

Antivirus Windows, signatures, chiffrement, pare-feu et Bureau à distance, une ligne chacun. Rien ne part avant **Lire la protection**. Rien n’est modifié.

- Une ligne refusée ou absente reste « Inconnu ». Un bandeau compte les lectures qui manquent.
- Avec un autre antivirus, Defender passe en mode passif. La ligne reste inconnue, car l’état de l’autre antivirus n’est pas lu.
- Le pare-feu montre le réglage du poste. Une stratégie de groupe peut le remplacer.

### Vieux profils

Profils du poste avec leur dernière utilisation. Les profils temporaires ou endommagés sont en tête. « Ancien » veut dire sans usage depuis 90 jours. **WAPTEXT ne supprime aucun profil.**

### Plantages

Applications plantées ou bloquées depuis sept jours, avec leur nombre, la dernière fois, la version et le module en cause.

### Diagnostic Windows

- **Disques** montre aussi les volumes amovibles.
- **Matériel** donne la version du pilote de chaque carte graphique. Si un autre poste du même modèle a déjà été lu, la dernière colonne dit « Même version » ou « Écart ». Elle ne dit pas quelle version est la bonne.

## Services Windows

Cinq services, toujours les mêmes : Impression, Windows Update, Transfert en arrière-plan, Orchestrateur de mises à jour et Horloge.

- Chaque ligne donne l’état et le mode de démarrage. Les boutons proposés suivent cet état : démarrer un service arrêté, arrêter ou redémarrer un service en marche.
- Un service désactivé, ou en train de changer d’état, ne propose aucun bouton. La raison est écrite à la place.
- **Relancer Windows Update** redémarre les trois services concernés, l’un après l’autre. Aucune mise à jour n’est cherchée ni installée.
- Si l’état a changé entre la lecture et l’envoi, rien ne part. Relisez.
- Après un diagnostic **Impression**, **Windows Update** ou **Horloge**, un bouton **Relancer un service…** ouvre cette liste pour le même poste.

## L’agent vu par WAPT

Dans **Agent WAPT → Maintenance → Service**, la première carte montre deux réponses côte à côte : celle de Windows sur le service, et celle du serveur WAPT sur l’agent, avec le dernier contact, la version, l’état des paquets, le nombre d’erreurs et d’opérations en attente, et la dernière opération. Un nombre que l’agent n’a pas donné n’est pas affiché. Un service en marche ne prouve pas que l’agent répond.

- Avant toute lecture, la carte reprend le relevé du parc déjà chargé et en donne l’heure.
- **Vérifier l’agent dans WAPT** relit la fiche sur le serveur. Le poste n’est pas contacté. Chaque valeur porte alors l’heure de cette lecture.
- Si le serveur refuse, la carte affiche « Réponse WAPT inconnue » avec la raison. Les autres valeurs restent celles du relevé, avec leur heure.
- Après une relance du service, une réponse de WAPT lue avant porte la mention « avant la relance du service ». Relisez.
- Une relance interrompue a pu laisser le service arrêté. L’état lu avant disparaît alors de la carte : relisez le service.

## Prévenir puis redémarrer

1. Ouvrez **Redémarrage**. Lisez les sessions pour savoir qui serait coupé.
2. Choisissez le délai : 5, 10, 15, 30 ou 60 minutes.
3. La confirmation montre le texte exact que Windows affichera.

Un bandeau reste ensuite en haut de toutes les vues, avec le nom du poste, le temps restant et **Annuler**. Le poste tient lui-même le délai : fermer WAPTEXT ne l’arrête pas.

- À la fin du délai, **Relire le poste** demande à Windows depuis quand il tourne et le compare à l’annonce. C’est la seule preuve du redémarrage. Un poste mal à l’heure ne fausse pas cette comparaison.
- Si Windows ne répond pas clairement à l’envoi, le bandeau l’écrit et garde **Annuler** : le délai a pu partir.
- Si la case « Fermer les applications » reste vide, une application qui attend une réponse peut retenir le redémarrage.
- L’ordre de redémarrage immédiat garde sa propre confirmation. Il n’a pas de délai, donc il ne s’annule pas.
- Les deux questions rappellent les sessions de la dernière lecture. Elles disent aussi quand rien n’a été lu, ou quand le poste a refusé le détail.
- Pendant la relecture d’un poste, le bandeau reste utilisable : un autre redémarrage s’annule sans attendre.

## Sessions ouvertes

Personne, type (écran du poste ou Bureau à distance), état et durée. Une session déconnectée depuis plus d’un jour ressort.

- **Écrire…** envoie un message de 240 caractères au plus, à une seule session.
- **Fermer…** ferme une seule session. Ses applications s’arrêtent sans rien enregistrer.
- Une session dont le poste ne donne pas l’heure d’ouverture garde ses boutons grisés. Rien ne la distinguerait d’une session ouverte entre-temps par la même personne.
- Certains postes refusent la lecture détaillée. La console donne alors au moins les personnes vues par Windows, sans état ni bouton. Une liste vide ne veut pas dire « aucune session », et la console ne l’écrit pas.

## Même geste sur dix postes

Cochez des postes dans **Postes**, puis **Service ou sessions…**. Deux gestes seulement : relancer un service, ou lire les sessions.

- Dix postes au plus. Les postes éteints, douteux, masqués par un filtre ou en trop sont écartés, et la liste dit pourquoi.
- Pour un service, lisez d’abord son état. En marche, il sera redémarré. Arrêté, il sera seulement démarré. Désactivé ou en train de changer, le poste ne reçoit rien et la raison est écrite.
- La confirmation nomme les postes à redémarrer, puis ceux à démarrer, et demande de recopier leur nombre.
- Les postes passent un par un. Au premier échec, la relance s’arrête. Chaque poste garde sa propre réponse, et les postes non touchés sont nommés.
- Après une relance incomplète, **Garder les postes restants** retire ceux déjà traités. Rien ne repart tout seul.

## Historique du poste

L’onglet **Historique** de la fiche réunit une seule liste datée : contacts, paquets installés ou en erreur, correctifs, arrêts brutaux, plantages, changements de nom, d’adresse ou d’utilisateur, et gestes faits depuis WAPTEXT. Chaque ligne porte sa source, qui s’ouvre d’un clic : journaux Windows, file et journaux du paquet, suivi des opérations ou Postes.

- **Lire ce qui manque** demande les paquets, les correctifs et les journaux Windows. Rien n’est lu tout seul.
- Les étiquettes du haut disent ce qui a été lu, refusé ou pas encore demandé. Cliquez sur l’une d’elles pour la relire.
- 7 jours, 30 jours ou tout, et **À vérifier seulement**. Les lignes cachées sont comptées.
- Un jour sans heure affiche « – ». Une ligne sans date n’est pas placée, elle est seulement comptée. Une date à venir est rangée à la fin, sous **Dates à vérifier**, avec son jour.
- Un message envoyé ou un redémarrage annoncé est « accepté ». Seul un geste relu sur le poste est « vérifié ».
- **Préparer un bilan…** reprend ce qui est affiché dans un texte modifiable. Relisez, retirez ce qui ne doit pas sortir, puis copiez.

Une date proche n’est pas une cause prouvée. L’écran et le bilan le rappellent.

## Approbation du domaine

Deux réponses du poste : le dernier échange avec le domaine et une vérification demandée à l’instant, avec le contrôleur qui a répondu et la date de lecture. Elles peuvent différer : la console les montre sans conclure. Une réponse inconnue affiche « – », et la console le signale quand aucune des deux n’est exploitable. Aucune jonction ni réparation n’est proposée.

## Administrateurs locaux

Les membres du groupe Administrateurs, trouvé par son identifiant Windows, donc quelle que soit la langue. Les comptes du poste, du domaine, de Windows et de Microsoft Entra sont distingués. Un compte supprimé, ou dont le domaine ne répond pas, est montré par son identifiant. « Liste incomplète » s’affiche si le poste n’a pas tout rendu. Lecture seule.

## Stratégies appliquées

La liste traitée par le poste, avec la date du dernier traitement, comparée aux liens des unités du poste dans l’annuaire. Chaque écart est « à vérifier » : un lien du domaine, du site ou un filtre de sécurité peut l’expliquer.

- Si l’annuaire refuse la lecture, la liste du poste reste affichée et le refus est écrit.
- Si le poste ne garde la trace d’aucun traitement, la console l’écrit et n’affiche ni « 0 » ni « aucune stratégie ».
- **Demander un traitement…** lance l’actualisation normale de Windows, sans forcer. La liste est relue après l’envoi. Si aucun nouveau traitement ne se voit en 90 secondes, la console l’écrit et le garde affiché. Elle ne redemande rien toute seule.

## Demander quelque chose à WAPT

Trois demandes, une fiche à la fois. Chacune montre sa cible, attend votre accord, part **une seule fois**, puis se vérifie. Un résultat incertain reste « À vérifier ». WAPTEXT ne le renvoie jamais seul.

| Demande | Avant | Après |
| --- | --- | --- |
| **Réveiller le poste** | Lire les adresses que le serveur utiliserait | **Relire le poste** : ping et dernier contact, séparément |
| **Recherche Windows Update** | Voir les correctifs connus | **Relire les correctifs** quelques minutes plus tard |
| **Retirer la fiche** | Enregistrer la copie de la fiche | Le serveur est relu pour confirmer l’absence |

- Le réveil est refusé si le serveur ne connaît pas l’adresse du poste, ou si un autre poste porte la même. Dans **Actions à distance**, le bouton **Réveiller le poste…** apparaît quand un seul poste est coché.
- La recherche est refusée pour un poste hors ligne au dernier relevé.
- Droit manquant ou fonction absente du serveur (403, 404) : la ligne affiche « – » et la raison.

### Retirer la fiche d’un poste disparu

**Éteint au départ.** Allumez-le dans Réglages → Fonctionnalités → Retrait d’une fiche WAPT.

1. Choisissez le poste. Son dernier contact doit dater d’au moins 90 jours.
2. **Enregistrer la copie…** écrit la fiche, l’inventaire, les logiciels, les paquets et les correctifs dans un fichier privé. Si une partie ne se lit pas, rien n’est écrit et le retrait reste fermé. Si le serveur ne rend qu’une partie d’une liste, la copie est gardée et marquée incomplète, à l’écran, dans le fichier et dans la confirmation. Elle vaut dix minutes et un seul retrait.
3. **Retirer la fiche…** affiche le nom, l’identifiant, le dernier contact et ce qui est effacé. Recopiez le nom pour confirmer.

Le compte de l’annuaire et le paquet propre au poste ne changent pas. Le serveur peut révoquer le certificat du poste. S’il recontacte le serveur, sa fiche revient. La copie sert à relire, pas à remettre la fiche.

## Bureau à distance

Un bouton ouvre le Bureau à distance de Windows avec le nom d’une fiche unique. WAPTEXT ne saisit aucune identité et ne garde rien.

## Ping continu

- Le graphique montre les 80 dernières mesures. Une croix marque chaque perte.
- Dessous : réponses, perte, minimum, moyenne, maximum et durée. Un tiret remplace une valeur qui demande au moins deux mesures.
- **Copier** reprend ce résumé, puis les dernières lignes. L’export CSV refuse d’écraser un fichier.
- **Adresses de réveil** compare l’inventaire à ce que le serveur utiliserait. Un refus se lit autrement qu’une liste vide.

### Tester la connexion d’une sélection

Cochez jusqu’à cent postes dans **Postes**, puis **Tester la connexion**. WAPTEXT cherche chaque nom dans le DNS et envoie un seul ping. Aucune commande ne part vers les postes.

Le tableau donne poste, DNS, réponse, latence et résultat. Vous pouvez l’arrêter : les postes non testés gardent un tiret. L’export contient exactement ce tableau. Un clic sur un compteur ouvre ces postes dans Postes.

Un poste qui ne répond pas au ping n’est pas forcément éteint. Son pare-feu peut l’ignorer.

## Maintenance de l’agent

Une ligne commune reste en tête de **Service**, **Cache** et **Journaux** : poste, agent, dernier contact et heure de chaque lecture.

### Service

- **Vérifier la file** lit les tâches connues de WAPT avant un redémarrage du service. Elle avertit, elle ne bloque pas. La réponse vaut deux minutes.
- Les horaires de l’agent sont repliés. La ligne de résumé donne le mode, la durée par semaine et la révision préparée.

### Cache

Volume, nombre de paquets, fichier le plus ancien, puis la liste. Cliquez sur un titre pour trier par nom, taille ou date. Une valeur non lue finit la liste. « Vide » veut dire zéro octet lu.

Au-delà du seuil choisi (1, 2, 5, 10 ou 20 Gio, 5 au départ), le volume porte la mention « À vérifier ».

**Vider le cache…** est **éteint au départ**. Allumez-le dans Réglages → Fonctionnalités → Vidage du cache WAPT.

1. Analysez le cache. Le vidage part seulement de cet inventaire.
2. La question donne le poste, le nombre de paquets, le volume et le dossier.
3. Seuls les fichiers `.wapt` de ce dossier sont supprimés, un par un. Un lien ou une jonction est refusé.
4. Si un fichier a changé depuis l’analyse, rien n’est supprimé. Si une suppression échoue, tout s’arrête là.
5. Le volume restant est relu. L’agent télécharge de nouveau ce dont il a besoin.

### Journaux

**Agent WAPT** et **Rapports WXQ** gardent chacun leur liste, par poste, jusqu’à la fermeture de la fenêtre ou un changement de compte. « Écrit récemment » signale un fichier modifié dans les dix minutes avant la lecture.

Dans les deux vues, **Ouvrir le dossier** reste possible sans lecture. L’écran affiche alors « Sans analyse préalable ».

### Redémarrage

Deux constats séparés, avec leur heure : le **retour du réseau** et le **dernier démarrage connu de WAPT**. Le second dit s’il est antérieur ou postérieur à votre demande. À moins de cinq minutes avant, il ne conclut pas, car les horloges peuvent différer. Un poste peut répondre au ping sans avoir redémarré.

### Débloquer

L’âge du relevé de file avance à l’écran. Deux minutes après la lecture, la case de confirmation se décoche. Relisez la file pour continuer.

### Compte Windows

La fenêtre de compte montre deux connexions séparées : celle de WAPT, qui ne change pas ici, et le compte Windows et annuaire de cette fenêtre.

### Poste cible

En tapant dans le champ du haut, jusqu’à huit postes du relevé s’affichent avec leur site et leur état. Flèches puis Entrée pour choisir, Échap pour fermer. Choisir un nom ne lance aucune lecture.

## Réglages

**Configuration → Réglages et transferts → Fonctionnalités**, sections « Poste Windows », « Agent WAPT » et « Parc ». Une fonction coupée disparaît de tous les écrans et Rust la refuse aussi depuis Ctrl + K, le clic droit et la console.

| Case | Clé | Au départ |
| --- | --- | --- |
| Contrôle rapide du poste | `quickCheck` | allumé |
| État de la protection | `protection` | allumé |
| Vieux profils Windows | `oldProfiles` | allumé |
| Plantages des applications | `crashes` | allumé |
| Bureau à distance | `remoteDesktop` | allumé |
| Adresses et relais de réveil | `wakeInfo` | allumé |
| Réveil d’un poste | `wake` | allumé |
| Recherche Windows Update sur un poste | `wuaScan` | allumé |
| Test de connexion d’une sélection | `pingBatch` | allumé |
| Vérification de la file avant de relancer le service | `queueCheck` | allumé |
| Noms proposés pour le poste cible | `targetHints` | allumé |
| **Retrait d’une fiche WAPT** | `removeHost` | **éteint** |
| **Vidage du cache WAPT** | `cachePurge` | **éteint** |

**Tout réactiver** n’allume pas les deux dernières. Il faut cocher leur case. Une configuration commune plus ancienne les laisse éteintes.

La lecture seule bloque le réveil, la recherche, le retrait, le vidage et le Bureau à distance. Les lectures restent ouvertes.

Les autres gestes ont chacun leur case : services, sessions, séries, historique, approbation, administrateurs locaux, stratégies. Dans **Annuaire → Quelles autorisations pour chaque opération**, chaque geste a sa ligne avec le droit nécessaire sur le poste.

Un redémarrage déjà annoncé reste annulable même si la fonction est coupée ensuite. En lecture seule, aucun envoi n’est permis, l’annulation comprise.

## Limites

- Un compte sans droit d’administration sur le poste verra des refus. Le poste doit être allumé et joignable par le réseau.
- L’historique lit les 7 derniers jours des journaux Windows. Les gestes et les changements sont ceux de la fenêtre ouverte : ils ne reviennent pas après une fermeture.
- Le bandeau de redémarrage appartient à la fenêtre. Après une fermeture de WAPTEXT, **Annuler un redémarrage annoncé…** reste possible dans Redémarrage.
- La comparaison des stratégies ne lit ni les liens du domaine, ni ceux du site, ni les filtres de sécurité.
- Réveil, recherche Windows Update et retrait demandent un serveur WAPT 2.6.1 ou 2.7.0 Enterprise reconnu et le droit correspondant.
- Le serveur dit qu’il a transmis un réveil. Il ne dit pas si le poste a démarré.
- WAPT répond de la même façon à un agent déconnecté et à un délai dépassé. Dans les deux cas, la recherche reste « À vérifier ».
- Le cache et les journaux passent par le partage C$. Les 200 fichiers les plus récents sont affichés. Le volume et le nombre comptent tout le dossier.
- La comparaison des pilotes et des modèles porte sur les postes lus dans cette fenêtre.
- L’annulation d’une tâche WAPT en attente n’est pas proposée. La commande de l’agent n’a pas pu être vérifiée.

## Essais à faire sur une machine de recette

Avec des postes de test, jamais sur le parc.

1. Contrôle rapide deux fois de suite sur un poste, puis sur un autre du même modèle. Arrêter le service WAPT entre les deux et vérifier la ligne « en défaut ».
2. Protection et profils avec un compte sans droit : lignes inconnues, aucune ligne « Bon ».
3. Réveil d’un poste éteint, puis **Relire le poste**. Annuler une première fois et vérifier qu’aucune demande n’arrive au serveur.
4. Recherche Windows Update avec un compte sans droit : « – » et la raison.
5. Test de vingt postes, arrêt au milieu, export ouvert dans Excel.
6. Cache : allumer le vidage, copier un paquet pendant la confirmation, vérifier le refus. Recommencer avec un paquet ouvert par un autre programme, vérifier l’arrêt et le volume relu.
7. Retrait d’une fiche fictive de plus de 90 jours : mauvais nom, annulation, puis retrait. Vérifier la copie, le certificat et l’absence dans la console officielle.

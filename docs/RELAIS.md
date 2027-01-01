# Commandes partagées et liaison locale

Cette branche expérimentale réutilise le registre de la console. Vous pouvez essayer les lectures sur un parc fictif sans connexion.

```bash
waptext-cli --demo --json inventory.summary
waptext-cli --demo --csv inventory.count
waptext-cli help workspace.sections
waptext-cli commands inventory
printf '%s\n' 'inventory.count' | waptext-cli --demo --json --stdin
printf '%s\n' '{"id":1,"name":"inventory.summary","args":{}}' \
              '{"id":2,"name":"commands.log","args":{}}' | waptext-cli --demo --session
```

Dans la page **Console**, entrez les mêmes commandes sur un relevé ouvert. Les résultats structurés de la CLI se trouvent dans `data.outputs[].value`. Le moteur Rust de ces trois commandes est `lectures::invoke`. La découverte historique par `commands` et l’aide par `help` restent disponibles. Les autres commandes de la console n’entrent pas dans le protocole distant.

| Commande | Donnée renvoyée sans argument | Limite |
| --- | --- | --- |
| `inventory.count` | Entier | Toutes les lignes du relevé chargé, indépendamment du filtre de la grille |
| `inventory.summary` | Objet avec total, ok, upgrade, error et other | OK, TO-UPGRADE, ERROR et tous les autres états, chacun compté une seule fois |
| `workspace.sections` | Tableau d’identifiants de section | Les interrupteurs du profil sont appliqués. La présence d’une page ne garantit aucun droit d’écriture. |

Les trois lectures supposent un relevé et les fonctions Console, Postes et espace de travail. La démonstration CLI est isolée. Avec une session Windows, les lectures ponctuelles de la CLI suivent le parcours SSO existant. Ne placez aucune identité ni aucun secret dans les arguments.

## Session de démonstration

`--demo --session` publie sur stdout une première ligne JSON contenant la révision fictive et les noms acceptés. Chaque ligne UTF-8 suivante, 8 192 octets maximum avec LF, contient un entier id strictement croissant à partir de 1, un nom et un objet args vide. Le programme conserve le même relevé en mémoire entre deux lectures. Fin de fichier pour quitter. Chaque résultat porte un identifiant. Le premier refus termine la session. Le mode ordinaire conserve stdout pour les résultats, stderr pour les erreurs texte et une enveloppe JSON en mode structuré. Les codes sont 0 pour une réussite, 1 pour un problème d’entrée ou de sortie, 2 pour la syntaxe, 3 pour la connexion et 4 pour une commande refusée.

`commands.log` affiche les 128 derniers événements en mémoire du processus. Chaque entrée décrit l’heure Unix, l’application, la révision, l’identifiant, le nom répertorié ou « unknown », l’origine et le statut. Aucune valeur de paramètre ni aucun résultat n’y figure. Ce journal concerne les trois lectures partagées. Il est local et disparaît à la fermeture. Pour consulter une commande CLI et sa trace dans le même processus, utilisez une session ou une expression groupée. La liaison ne donne aucun accès au journal.

## Canal Relais v1 sous Windows

L’application graphique reconnaît uniquement l’argument isolé `--relais-stdio-v1` avec deux tubes hérités. L’utilisateur doit consentir dans la boîte Windows, fermée par défaut sur le refus. L’application appelante n’est pas authentifiée par cette boîte. N’acceptez que le lancement que vous venez de demander. La liaison n’ouvre ni port ni serveur et ne connecte aucun utilisateur. Elle attend un relevé valide de la console. Aucune requête au serveur n’est produite par une lecture Relais.

Chaque ligne JSON UTF-8 se termine par LF et tient dans 16 384 octets. L’ordre est `link`, `login`, `catalog` puis `call` et `result`. Une seule page de catalogue, trois commandes de lecture et aucun argument. `profil-local` et `lecture` décrivent le canal. Le contrôleur vérifie le profil local, les interrupteurs et le relevé. La liaison expire après cinq minutes. Masquage, expiration, révision obsolète, confirmation en attente, rupture de session, entrée invalide ou identifiant déjà utilisé interrompent les échanges. Le client traite une révocation ou une fin de flux comme une clôture définitive et ne réessaie aucune commande. Les identifiants sont propres à la liaison. L’assistant garde la correspondance avec son plan.

Les essais Rust de `terminal::session`, `controller::relais` et `lectures` couvrent la valeur métier, les refus et les limites du journal. Les tubes natifs et le dialogue de consentement doivent encore être observés sur un bureau Windows isolé. Ce protocole ne propose ni envoi, ni commande libre, ni confirmation distante.

## Piloter la fenêtre liée

Cette extension v1 reste sur une branche de travail. Le ZIP du Trio correspondant à la révision `5d1332a` expose seulement les trois lectures décrites plus haut. La commande historique `waptext-cli open` ouvre un lien dans une console séparée. Elle ne s’attache pas à la fenêtre pilotée.

Dans cette extension, une deuxième question Windows propose d’autoriser la navigation. Le choix initial conserve uniquement les lectures. En cas d’accord, le catalogue ajoute les commandes que le profil autorise. Le transport, les limites, la révision et les protections du canal restent identiques. Le logiciel appelant doit toujours contrôler le catalogue de la session en cours.

| Commande | Effet | Paramètres | Résultat en cas de réussite |
| --- | --- | --- | --- |
| `workspace.open` | `navigate` | `section` texte, clé exacte d’une page de consultation autorisée | `{"opened":true}` |
| `workspace.focus` | `navigate` | Aucun | `{"focused":true}` si Windows accorde le premier plan |
| `inventory.by_user` | `read` | `user` texte, compte exact affiché dans le relevé | `{"machines":[{"id":"…","name":"…"}]}` |
| `inventory.open` | `navigate` | `id` texte issu du dernier rapprochement de cette liaison | `{"opened":true}` si la fiche affichée correspond à l’identifiant |

Les ouvertures emploient le parcours de la console. L’ouverture d’une page peut entraîner ses lectures habituelles. Aucune commande ne valide un envoi ou une confirmation. Une boîte de dialogue ouverte, un champ en cours de saisie, une page sensible ou un changement du relevé empêchent le pilotage. Le programme peut demander le premier plan à Windows sans lui imposer le changement. Un refus ne se rejoue pas automatiquement.

La liste fournie par `workspace.sections` concerne les pages accessibles au profil. Pour le pilotage, retenir seulement les pages de consultation suivantes lorsqu’elles sont présentes et que la fenêtre permet le geste.

`Postes`, `Parc`, `Supervision`, `Depot`, `Applications`, `Operations`, `Lots`, `Accueil`, `Terrain`, `Annuaire`, `Analyse`, `Requetes`, `Garanties`, `Traiter` et `Inventaire`.

### Rapprocher un demandeur et une fiche de poste

1. Obtenir l’accord de l’opérateur pour transmettre le compte exact du demandeur entre les deux connecteurs. Traiter le compte, les noms et les identifiants en mémoire, en dehors du modèle et des journaux. WAPTEXT ne peut pas vérifier l’usage ultérieur qu’en fait l’application appelante.
2. Appeler `inventory.by_user`. WAPTEXT redemande l’accord dans sa fenêtre avant de rapprocher les observations du relevé. Les fonctions de fiche et de liens utilisateurs-postes doivent être disponibles. Aucun accès à l’annuaire. Un compte connecté ou le dernier compte vu ne prouve pas la propriété d’un appareil. Le domaine reste obligatoire s’il figure dans le relevé. Seule la casse ASCII est ignorée.
3. En présence de plusieurs correspondances, présenter les choix à l’opérateur. Un résultat vide ne doit provoquer aucune ouverture. Une donnée ambiguë, un identifiant non exploitable ou plus de 32 réponses bloque le rapprochement.
4. Appeler `inventory.open` avec l’identifiant choisi. WAPTEXT demande une confirmation du choix en cas de réponses multiples. Une ouverture consomme la liste. Une autre recherche annule la précédente. Le moteur vérifie l’identité, la révision et les droits avant d’accepter la réponse de la vue. Une réponse négative, une révocation ou une fermeture termine l’étape.
5. Avec `workspace.focus`, demander le premier plan pour la fenêtre liée. Un changement de focus refusé par Windows laisse l’opérateur choisir lui-même sa fenêtre.

Les tests du module Rust `controller::relais` et de `Tests/test-navigation-relais.js` couvrent le protocole et le rendu avec des données synthétiques. La prise de premier plan et les confirmations restent à contrôler sur un bureau Windows isolé avec les applications lancées ensemble.

# Reprise de WAPTEXT 3.5-2

État du 28 décembre 2026. Repartir du tag `v3.5-2` ou de la branche `dev/console-3.5` après vérification de leur contenu. La branche principale conserve la référence 3.4-1. Les configurations privées ne font partie ni des sources, ni des archives. Lire [le relais](../RELAIS-CODEX.md), [la matrice](PARITE.md) et [la recette](RECETTE-WINDOWS.md).

## Reproduire sans serveur

Décompresser l’archive complète Windows x64. Dans son répertoire Banc, depuis cmd, lancer ces trois commandes.

~~~text
waptext-cli.exe --demo selection.audit
waptext-cli.exe --demo waves.plan 5 50 sites
waptext-cli.exe --demo --json --stdin < Recettes\15-vagues-multisites.wx
~~~

La première lecture doit retrouver 1 896 fiches prêtes dans le jeu des 2 844 postes. Pour les sources, suivre [la reconstruction](../RECONSTRUCTION.txt) avant de lancer les tests. Le workflow manuel construit et vérifie les archives sur Windows. Il ne publie aucune release et ne signe aucun fichier.

## Étapes vérifiables

| Révision | Changement |
| --- | --- |
| `a5ea135` | Référence générique 3.4-1 utilisée pour les mesures |
| `a2954c9` | Sélection partagée, panier, vagues, contrôles Rust, profils, atelier, dépannage, horaires et cartes |
| `7c72983` | Huit rubriques, accès au lot par site, correction du délai monotone, relecture des parcours |
| `d3d0d20` | Suivi des files et des journaux, rapports, catalogue API versionné, assistant de requêtes, contrôle de l’installation individuelle |
| `f3c7616` | Attente de la connexion effective dans la recette et ajout du banc de vingt cycles |
| `968cb24` | Détection du client, packs privés, carte, arbre AD, audits et raccourci WAPTEXT |

Les vues doivent continuer à utiliser les mêmes panneaux de sélection, de campagne et de suivi. La carte sert les postes et les lots. Les pages de configuration partagent le même sélecteur natif et la validation Rust. Aucune autre version exécutable de WAPTEXT antérieure à 3.4-1 n’a été retrouvée pour la comparaison.

## Livraison

[Windows x64, construction 52338703089](https://github.com/M4D135/WAPTEXT/actions/runs/52338703089) a validé le commit `968cb24`. La release conserve les ZIP de la CI sans les renommer. Le fichier privé `WAPTEXT-Master.json` au format 2 est facultatif. Il complète le format 1 avec le mode de lecture du site, les préférences et, si choisi, le serveur par défaut. Les widgets restent dans le fichier d’affichage individuel. Les anciens formats de sites et de thème sont maintenus.

Le tag de livraison `v3.5-2` pointe sur `5ace16c`. Après publication, la recette du binaire sur le bureau Windows a également abouti. Voir le [complément au rapport](RECETTE-WINDOWS.md#complément-après-publication). Reproduire la latence des relances avec `WAPTEXT.exe --verifier` et les mêmes intervalles avant toute conclusion sur la cause.

## Suite des contrôles

- Vérifier le client, le serveur par défaut et l’import de widgets sur deux profils Windows distincts en suivant [Configuration](CONFIGURATION.md). Le choix du fichier local signé est limité à la session.
- Vérifier l’arbre avec une branche déléguée, un conteneur et une réponse incomplète. Les scénarios actuels utilisent des données fictives.
- Revoir le fond local avec des lieux extérieurs à la métropole. Le passage vers un lot reste soumis à la révision du relevé.

## Prochain défaut à reproduire

1. Sur un profil de bureau de recette isolé, chronométrer une relance immédiate après fermeture et une relance après libération des processus WebView2. Comparer les temps du signal Init et de la première fenêtre utilisable. Ne pas supprimer un profil existant pour ce test. Poursuivre les mesures de mémoire et d’accessibilité à 125 et 150 %.
2. Sur un serveur de recette identifié avec un client WAPT compatible, comparer les [lectures de file et journaux](SUIVI-REQUETES.md) avec la console officielle pour un seul poste de démonstration. Tester la signature volontaire, le refus, la perte de liaison et le relevé ancien. Mesurer les extraits effectivement conservés après filtrage. Vérifier la liste de rapports pour un compte restreint. Le catalogue de la distribution 2.6.1.17896 reste une référence statique.
3. Vérifier la [reprise d’un pilote](CAMPAGNES.md) après interruption, après expiration du plan et après reconnexion avec le même compte. Conserver un état indéterminé tant que la relecture ne prouve rien. Tester ensuite la résistance des reçus à deux sessions concurrentes.
4. Maintenir le retrait de dépendance en simulation tant que la preuve de révision, le signataire, le journal durable et le retour arrière du paquet hôte ne sont pas validés. Tester les horaires sur une machine jetable avec agent occupé, cycle veille et retrait du paquet avant activation sur un poste.
5. Pour le portage, isoler les décisions encore détenues par les écrans, typer les échanges restants, puis reprendre le raccordement des tâches locales du paquet horaire. Conserver le contrat d’installation de l’agent. La mise en domaine reste exclue.

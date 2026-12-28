# Matrice de parité de WAPTEXT 3.5-3

Une lecture simulée vérifie le comportement du code sur des réponses fabriquées. Les scénarios Edge et Chromium emploient un pont simulé. La colonne « Suite » indique la preuve disponible et le travail restant. Voir [la recette Windows](RECETTE-WINDOWS.md) pour les résultats d’exécution.

| Besoin | Implémentation | Suite et état | Prochaine vérification |
| --- | --- | --- | --- |
| Navigation compacte | 35 pages, huit rubriques, raccourcis, sélection visible | Console et Lots, navigateur simulé | Lecteur d’écran et zoom Windows |
| Sélection sur tout le parc | Postes, groupes nommés, filtre dynamique, 20 annulations, classification Rust | Lots et vues, 10 tailles de 0 à 10 000 | Relevé réel tronqué ou réordonné |
| Panier ordonné et pilotes | Moteur Rust de campagnes et même panneau pour les vues liées | Campagne, pilotage, lots, tests Rust, simulé | Confirmation et relecture sur deux machines isolées |
| Interruption | Reçus DPAPI par poste et paquet, reprise explicite et blocage avant renvoi | Tests de réservation, de confirmation et de chiffrement Windows | Interruption de processus et relecture après reconnexion |
| File et journaux par paquet | Lectures bornées, demande signée facultative par le client local, repli sur le relevé WAPT | Suivi et projections Rust, simulé | Signature effective, droits partiels, agent indisponible, taux de lignes masquées |
| Débloquer | File, garde sur activité récente, service et exercice de dépendance | Déblocage et contrôle Rust, partiel | La modification signée du paquet machine est absente. Contrôler le contrat et le retour arrière avant intégration |
| Tableau de bord et widgets | Composition, filtres, annulation et rétablissement, tableau paginé, graphiques et correspondances | Widgets, graphiques, filtres et épinglage, simulé | Restauration après redémarrage, lourds rapports et accessibilité |
| Rapports WAPT | Répertoire autorisé, identifiants de rapports, lecture et historique | Requêtes, assistant et projections Rust, simulé | Compte Reporting limité et serveur sans ce module |
| Création de requêtes | Critères, tri, modèles de session et SELECT de relecture | Assistant, simulé. Sauvegarde côté serveur absente | Comparer les résultats avec le même périmètre dans Reporting |
| Catalogue des API | Référence hors ligne du serveur 2.6.1.17896 | Inventaire statique de 236 opérations sur 160 chemins | Refaire la comparaison à chaque version du serveur |
| Carte métier | Sites, signaux, zoom, méridien 180°, fiches et lot par site | Terrain, tests Rust et DOM sur 26 lieux | Élargir la couverture du fond local et tester les zones très denses |
| Inventaire | Dernier relevé WAPT en premier, détail de fiche et WMI manuel | Inventaire, ciblage, accès, inventaire direct, simulé | Machine hors ligne, C$ et délégations WMI réelles |
| Service et horaires | Moteur Rust, aperçus sans effet, paquet agent autonome | Tests Rust et Python, simulation du déploiement | Reprise de veille, changement de fuseau, agent occupé et désinstallation en machine jetable |
| Console | 18 commandes communes, aide, audit, scripts et banc | Tests CLI et 16 recettes de démonstration | SSO réel, commandes supplémentaires et équivalence graphique |
| Client WAPT | Service local, deux vues HKLM, emplacements usuels et choix signé de session | Tests des chemins et des priorités, interface simulée | Vérifier une installation personnalisée signée sur un banc WAPT |
| Configuration portable | Fusion CSV et configuration, service de préproduction, fichier maître près du programme, ZIP facultatif, CLI locale | Tests Rust dans les deux ordres, chargement CLI v1 à v3, refus sans repli, interface Chromium | Vérifier les widgets sur deux comptes de recette distincts |
| Profils et Atelier | Fusion, alias, DN échappés, choix manuels, reprise et contrôle de révision | Tests Atelier, fusion, profils, simulé | Seuls les champs compatibles sont repris |
| Annuaire et renommage | Consultation, contrôles, renommage et déplacement préparés | Renommage, annuaire et tests Rust, simulé | Délégations AD sur une unité d’essai. Mise en domaine exclue |
| ACL, WADS et signature | Contrats et contrôles de version, opérations distinctes | Permissions et imagerie simulées | Contrats réels et comptes limités. Aucun changement de droits ou d’image en recette |
| Portage Rust | Hôte, gestionnaires, CLI, validation, vagues, horaires, projections et installation individuelle | Compilés et testés. Portage partiel | Restent le rendu HTML/CSS/JS, les adaptateurs Python WAPT, l’intégration locale de signature et le raccordement des tâches d’horaires |
| Distribution | Setup individuel, console portable, Config et deux paquets DEV | Vérification des archives et du contenu | Signature et cycle de vie des paquets dans le circuit de recette autorisé |

La référence de code retrouvée est la 3.4-1. Les parcours historiques de WAPTEXT plus anciens n’ont pas pu être comparés sur un autre exécutable. Le remplacement intégral de la console officielle reste à qualifier.

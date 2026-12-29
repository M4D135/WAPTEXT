# Recette Windows de WAPTEXT 3.5-11

Le 29 décembre 2026, [GitHub Actions sur Windows x64](https://github.com/M4D135/WAPTEXT/actions/runs/52536047075) a construit le [code 7bacb34](https://github.com/M4D135/WAPTEXT/commit/7bacb34). Le [test sur le bureau Windows](https://github.com/M4D135/WAPTEXT/actions/runs/52538347776) réutilise le ZIP issu de cette compilation. La [recette 3.5-10](https://github.com/M4D135/WAPTEXT/blob/v3.5-10/docs/RECETTE-WINDOWS.md) reste disponible.

## Rapports et comptes

Pont WebView simulé. La connexion entraîne une lecture de la liste, même lorsque la demande vient du bouton des rapports. Les titres sont partagés avec les widgets et retirés à la déconnexion. Tests des titres manquants, des seuils numériques, du refus 403 et de la mise à jour des épingles portables sans écriture de profil. Aucun rapport exécuté pendant ces essais.

Dans l’explorateur, les tests simulent les états d’un utilisateur et d’un poste, une fiche obsolète, une confirmation annulée, un refus et une relecture incohérente. Aucune modification sur un domaine réel. Les droits délégués, les effets de l’écriture conditionnelle et la réplication restent à valider sur un annuaire de recette.

Les scénarios sont dans [le test des rapports](../Tests/test-rapports-demarrage.js) et [le test de l’explorateur](../Tests/test-arbre-ad.js).

## Sites et lieux

- Les [tests du siège commun](../Rust/src/studio/locations/headquarters.rs) vérifient le maintien des autres codes rattachés, le réimport, la priorité des choix directs et les listes vides ou pleines. Le test d’un ancien dossier sans parent vérifie la proposition, les coordonnées de destination et l’absence de double compte. Seul le lieu retenu reçoit un code explicite si le profil utilisait les OU.

- Les [tests du référentiel](../Rust/src/studio/locations.rs) appliquent, déplacent et retirent un lien sur un même relevé. Le tableau, le bandeau et les indices hors carte suivent le code de destination. La restauration retrouve le code et l’origine du relevé initial. Les tests contrôlent aussi les services importés après édition et réimport, les champs exclus de la copie et le refus des indices périmés.
- Dans Chromium, [la vue produite par Rust](../Tests/test-terrain.js) trie les lieux et vérifie les aperçus de duplication et de suppression sur la bonne fiche, puis les annule. Le [tri des huit en-têtes](../Tests/test-tri-lieux.js) est vérifié à la souris et au clavier avec les accents, les nombres, les coordonnées signées et les champs vides.
- Le [parcours de rattachement](../Tests/test-rattachements-vues.js) contrôle les vues, les groupes et les lots sans nouvelle lecture réseau. Il ignore une réponse d’une ancienne révision et bloque les cibles masquées. La [campagne simulée](../Tests/test-campagne.js) conserve les mêmes cibles dans l’ordre prévu si le tri des sites change pendant le recalcul.
- Le [constructeur de recherche](../Rust/src/studio/locations/maps.rs) encode les caractères réservés et refuse les entrées invalides. Le [test de fiche](../Tests/test-google-lieux.js) simule l’ouverture, préserve le brouillon et refuse les coordonnées hors limites. Aucun appel à Google pendant ces essais. L’ouverture du navigateur par défaut et la recherche publique restent à vérifier sur un poste autorisé.

## Supervision et présentations

- [Supervision dans Chromium](../Tests/test-supervision.js) sur 384 postes fictifs. Un filtre retient 77 fiches et ouvre les sept postes en erreur. Pour une épingle par date de contact, les identifiants des 96 postes du jour choisi et des 192 postes avec une date exploitable sont vérifiés. Les autres lignes sont écartées. Un essai complémentaire sur 10 000 postes et 40 widgets passe du parc entier à 2 000 fiches pour un site sur sept largeurs de 600 à 1 920 pixels. Les 40 indicateurs se répartissent sur neuf diapositives et restent présents dans la demande d’export, sans autre lecture d’inventaire. Une recherche qui conserve les 384 postes masque quand même l’historique global.
- [Éditeur 16:9](../Tests/test-presentation.js) au clavier et à la souris. Vérification des dispositions en mode large et compact, de l’annulation, des limites, des pages vides et de la navigation. L’éditeur utilise les données à l’ouverture. Aucun chargement de parc supplémentaire pendant la projection et les cinq demandes d’export.
- [Composition](../Rust/src/prefs/supervision.rs) et [exports Rust](../Rust/src/presentation_export.rs). Les contrôles incluent le refus des conflits de révision, l’exclusion des résultats dans les préférences, l’ordre des indicateurs, le centre des anneaux, les seuils dans le PDF et les références internes des documents.

## Lecture des unités de sites

Les [tests du lecteur](../Rust/src/studio/locations/site_ous/tests.rs) simulent les réponses d’Active Directory. Ils couvrent les suffixes de 1 à 4 lettres, les codes déclarés, les motifs, les alias, les services et l’exclusion de la préproduction. Une réponse interrompue, trop volumineuse ou privée d’une branche écarte tous les résultats de la lecture. Deux codes concurrents de même priorité pour un lieu non codé doivent bloquer la fusion. Un tag exact sur une OU doit primer sur un motif plus général du lieu. La lecture reste désactivée pour une configuration de simulation, même quand les indicateurs sont des chaînes de caractères.

Dans le test de bureau ci-dessous, le domaine de la configuration et celui de la racine fictive sont volontairement différents. L’import doit rester possible avec les fichiers seuls, sans exporter les chemins d’annuaire. Cette recette ne valide pas la connexion LDAP sur un domaine réel.

Pour la recette sur un domaine de test autorisé, comparer le nombre d’enfants directs visibles avec le bilan des OU, puis vérifier **Codes des lieux**. Contrôler qu’une sous-unité ne fournit aucun code. Dans la console, basculer sur **Fichiers seuls** puis **Lire les OU du domaine** et comparer les résultats. Dans Config, effectuer les deux analyses avec et sans **Lire les OU de sites du domaine Windows**. Comparer les codes résolus du JSON et du ZIP.

## Codes des lieux et rattachement dès le premier import

Le premier CSV ne comporte aucun identifiant renseigné. La colonne `VilleId` contient le nom de la commune. Le lieu fictif Aalys porte les alias Campus et Siege. La configuration déclare BB et son service 007, sans parent codé. Le préfixe unique du siège donne AA. Vérifier le lien **BB → AA** sans renseigner de destination.

Le deuxième lieu s’appelle Atelier Ouest et possède l’alias Rivage Bleu. Dans la configuration, le motif `Rivage *` donne QZ. Ce code ne figure ni dans le nom ni dans l’alias. Son service est 024.

Le second CSV retire l’alias Siege. Le service de préproduction passe de 007 à 008 et celui de QZ passe de 024 à 026. Ces changements permettent de vérifier que la copie utilise les nouvelles sources et retrouve le rattachement déjà enregistré dans le dossier.

## Reproduire le test du ZIP

Dans **Actions → WAPTEXT Windows x64 DEV**, choisir la branche de développement. Lancer le workflow en laissant le champ `portable_run` vide. Après la construction, lancer le même workflow avec le numéro de cette exécution dans `portable_run`. Les artefacts sont conservés sept jours. Le contrôle vérifie la provenance et le SHA-256 avant extraction. Le [script de bureau](../Tests/bureau-portable.ps1) exige le profil Windows éphémère du runner GitHub.

1. Vérifier le marqueur portable et l’absence de fichier maître dans le ZIP extrait. Lancer `WAPTEXT.exe --verifier --outil Pack`. Le signal WebView2 est arrivé en 8 548 ms, lancement du processus compris. Cette sonde laisse le dossier sans fichier maître.
2. Ouvrir `Config/WAPTEXT-Config.exe`. Choisir **Fichiers** pour charger le CSV fictif sans identifiants puis le JSON de préproduction décrit ci-dessus. Le test ne renseigne aucun rattachement à la main.
3. Cliquer sur **Analyser la sélection**, puis utiliser **Exporter le ZIP** et **Créer WAPTEXT-Master.json** dans un dossier vide dont le chemin contient un espace. Vérifier les deux chemins affichés dans **Fichier relu et vérifié**, la présence des fichiers et celle du bouton **Ouvrir le dossier**. L’ouverture de l’Explorateur reste à contrôler manuellement.
4. Comparer les empreintes des deux JSON, celui du ZIP et celui enregistré seul. Elles sont identiques. Vérifier les trois fiches, la latitude 46,5 du site AA, le service 015 de BB, le rattachement de BB à AA et le service de préproduction 007. Le lieu QZ doit garder son alias, sa latitude 46,7 et le service 024. Le motif et les sections brutes de la configuration ne doivent pas apparaître dans les copies. Les chemins d’annuaire doivent rester absents.
5. Ouvrir la console, choisir **Sombre** puis la fermer. Contrôler que le fichier maître apparaît au côté du programme sans export. Relancer la console et importer les deux sources dans **Configuration portable**. Attendre le code BB dans l’aperçu puis cliquer sur **Enregistrer dans ce dossier portable**. Vérifier les trois fiches, les services, les coordonnées, le rattachement et la conservation du thème.
6. Modifier la source comme indiqué ci-dessus. Reprendre le CSV et le fichier de codes dans WAPTEXT Config, puis dans la console. **Dans les deux cas, créer les copies JSON et ZIP avant d’enregistrer dans le dossier.** Vérifier les octets du maître de chaque paire, le lien BB → AA, les services 008 et 026 et les trois sites. Contrôler aussi le fichier de sites inclus dans chaque ZIP. L’empreinte du fichier actif doit rester inchangée après les exports.
7. Enregistrer directement dans la console. Vérifier le nouveau service et le rattachement, puis relancer, choisir **Clair** et fermer la console. Relire le thème et le lien sur disque. Avec `waptext-cli.exe --json --config`, contrôler le mode portable, les trois sites et la préproduction.
8. Rouvrir la console avec `--outil Supervision`, choisir **Essayer la démonstration** puis **Présenter**. Exporter le HTML dans le dossier de test avec le sélecteur natif. Contrôler la présence de la deuxième page, du titre **Postes du parc** et l’absence de script, de noms de postes et d’identifiants de démonstration. Projeter la première diapositive, avancer, contrôler la disponibilité du retour en arrière et revenir à l’éditeur. Comparer les empreintes du profil avant et après cet essai.

## Vérifications complémentaires

PC de recette Windows 11, build 26300. Le ZIP vérifié a été extrait sans profil de production. WebView2 a répondu en 2 303 ms. La console a enregistré les thèmes, importé deux sources et exporté le JSON et le ZIP avant enregistrement direct. Les 12 widgets et trois diapositives sont restés présents après réouverture. Le contrôle a couvert une préproduction sans parent, un siège ayant déjà un autre lien, la proposition sans saisie et le maintien du premier lien. Tri par site dans les deux sens, ouverture de la fiche, option de recherche sans envoi, duplication annulée, suppression confirmée et restauration vérifiées. Les 16 recettes CLI et la projection de démonstration ont réussi.

Dans Edge sur le même PC, une copie de la page du ZIP avec pont simulé a vérifié la lecture des titres, l’actualisation depuis le widget, la purge à la déconnexion et la confirmation de déverrouillage d’un utilisateur fictif. La première lecture de la sortie du navigateur a échoué. Les deux contrôles ont ensuite été vérifiés séparément par un repère de rendu activé après les assertions.

WAPTEXT Config a démarré sur le PC. Le pilote de test n’a pas identifié la boîte de sélection après « Fichiers » sur ce bureau. L’import et les deux exports de Config sont vérifiés sur le bureau Windows de GitHub Actions.

| Environnement | Résultats |
| --- | --- |
| Windows x64, construction | 537 tests Rust réussis, tous programmes confondus. Contrôle de compilation de toutes les cibles. Cinq avertissements de fonctions inutilisées dans la bibliothèque de test. |
| Windows x64, adaptateurs | Sept tests Python des horaires, contrôle des cinq points d’entrée de l’adaptateur sur processus simulés, quatre aperçus horaires. Contrôle du marqueur neuf, des JSON v1 à v3, d’une archive antérieure et du refus sans repli. |
| Windows x64, interface | 48 suites JavaScript, dont les parcours Chromium hors ligne, l’enregistrement automatique, les quatre reçus d’export, les filtres par site et les transferts de sélection. Ces parcours utilisent des réponses simulées. |
| macOS | 437 tests de bibliothèque avec le moteur Windows provenant du ZIP 3.5-10, 60 tests du préparateur et 48 suites JavaScript. Relecture des imports dans les deux ordres, enveloppe et JSON brut, export des sites et comparaison du fichier maître avec celui de l’archive ZIP. Le sélecteur Windows est remplacé par un dossier temporaire dans cet essai. |
| Archive | Vérification indépendante des 34 fichiers du ZIP. Trois exécutables, deux chargeurs WebView2 vérifiés, ressources, licences, marqueur, exemples, 16 recettes et trois rapports. Absence de configuration active et d’installateur. |

## Temps de calcul

Dans la CLI Windows, trois séries de 50 mesures après cinq échauffements sur 2 844 postes fictifs en mémoire. Les couples indiquent la médiane et le 95ᵉ percentile en microsecondes. Le réseau et le rendu de la fenêtre sont exclus. Les relevés complets se trouvent dans `Banc`.

| Opération | Série 1 | Série 2 | Série 3 |
| --- | ---: | ---: | ---: |
| Filtre cumulatif | 747 / 798 | 765,5 / 798 | 759,5 / 868 |
| Répartition des sites | 444 / 494 | 447 / 499 | 450,5 / 678 |
| Plan de vagues | 3 744,5 / 5 361 | 3 735,5 / 3 953 | 3 649 / 4 165 |

Les 16 recettes ont réussi et `selection.audit` a retrouvé 1 896 fiches prêtes. Le catalogue des commandes a été comparé au fichier de référence.

Sur macOS arm64, le [banc des vues](../Tests/bench-vues.js) a exécuté vingt cycles dans Chromium 159, sur 3 000 postes synthétiques, sans erreur. Les médianes et 95ᵉ percentiles sont de 38,5 et 50,8 ms pour le filtre, 47,1 et 68,3 ms pour la pagination, 33,4 et 34,3 ms pour l’ouverture de fiche. Ces mesures concernent le navigateur hors ligne avec un moteur simulé.

## Limites

Les tests utilisent des postes fictifs. Aucun accès au parc ni déploiement. La signature WAPT, la lecture de la file et des journaux sur un agent réel, le client installé dans un dossier personnalisé, les délégations d’annuaire et les effets d’une campagne restent à vérifier sur un banc adapté. Consulter la [matrice de parité](PARITE.md).

# Explorateur AD

L’écran **Annuaire → Explorateur AD** consulte les unités d’organisation, les conteneurs et leurs objets avec le compte d’annuaire actif. Ouvrir cet écran ne déclenche aucune requête LDAP.

## Choisir une unité

1. Dans **Configuration → Entreprise**, vérifier la branche de lecture. En profil générique, choisir une OU située sous le domaine Windows actif. Si le profil vient de changer, rouvrir l’application.
2. Dans **Explorateur AD**, utiliser **Charger les sous-unités** pour lire le premier niveau. Les lignes marquées **OU** sont des unités d’organisation. **CN** désigne ici un conteneur.
3. Déplier un niveau avec la flèche. Le premier dépliage lit uniquement ses enfants directs. Replier puis rouvrir le même niveau réutilise le dernier relevé. Le nombre à droite compte les enfants lus. Un signe **+** signale une réponse partielle.
4. Cliquer sur le nom pour choisir le périmètre. La sélection est indépendante du dépliage. Le fil d’Ariane permet de remonter aux parents. **Épingler cette unité** ajoute un raccourci de session au-dessus de l’arbre.
5. Ouvrir **Chemin LDAP** pour vérifier ou sélectionner le nom distinctif complet. L’application conserve le chemin renvoyé par l’annuaire, y compris les virgules protégées et les octets UTF-8 échappés.

Le filtre de l’arbre porte sur toutes les branches déjà lues, même repliées. Il ignore la casse et les accents français usuels et conserve les parents utiles. Il ne consulte pas l’annuaire. Une unité absente du filtre peut encore exister sous une branche jamais ouverte.

## Chercher des objets

**Rechercher** utilise un nom, un compte ou une adresse DNS. La correspondance exacte est proposée par défaut. **Commence par** demande au moins deux caractères. **Afficher le contenu** liste les objets du type choisi sans appliquer le nom saisi. Cocher **Inclure les sous-unités** pour étendre la lecture aux descendants de la sélection.

**Actualiser cette branche** relit les enfants directs. **Actualiser** dans la liste des objets rejoue la recherche. Un changement de GUID au même emplacement retire les anciennes sous-branches et leurs favoris. Une erreur de lecture laisse le dernier arbre en place. Vérifier le message de statut avant d’en tirer une conclusion.

| Commande dans l’arbre | Effet |
| --- | --- |
| ↑ et ↓ | Déplacer le focus entre les lignes visibles |
| → | Ouvrir le niveau ou viser son premier enfant visible |
| ← | Replier le niveau ou remonter vers un parent visible |
| Début et Fin | Atteindre la première ou la dernière ligne affichée |
| Entrée ou Espace | Choisir le périmètre de recherche |
| F5 | Actualiser la branche sélectionnée |

## Limites et contrôle

L’arbre pagine les descendants visibles par groupes de 40. Les favoris et les relevés restent en mémoire pendant la session. L’historique conserve jusqu’à 40 recherches avec un budget de 12 Mio pour les lignes, en gardant toujours la dernière recherche. Son effacement réinitialise également l’arbre et les favoris.

Le compte et le périmètre Windows déterminent les éléments visibles. Une branche vide ne prouve pas l’absence d’objets. Les liens WAPT sont recalculés à partir du parc chargé. Cet écran ne réalise aucune écriture dans l’annuaire.

Le test Rust `arbre_synthetique` génère `arbre-ad.json` à côté du fichier indiqué par `WX_FIXTURES`. Le parcours `Tests/test-arbre-ad.js` ouvre ces vues dans Chromium avec un pont simulé. Il vérifie le clavier, les branches imbriquées, les favoris, le chemin échappé, le filtre et les critères conservés. Une recette sur un annuaire de test autorisé reste nécessaire pour valider la délégation et les réponses LDAP réelles.

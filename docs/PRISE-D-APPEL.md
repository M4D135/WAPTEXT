# Prise d’appel, Ctrl + K et liens

Une personne appelle : ce guide va de son nom à son poste, puis au geste utile. Le détail d’un poste est décrit dans [Fiche du poste](FICHE-DU-POSTE.md).

## Du compte verrouillé au poste fautif

Dans l’explorateur AD, ouvrez la fiche d’un compte verrouillé. Sous ses informations, **Lire les verrouillages récents** lit en un clic le journal Sécurité du contrôleur qui les regroupe (l’émulateur PDC, à défaut celui de la session). La synthèse donne :

- le nombre de verrouillages sur 24 h, 3 jours, 7 jours ou 30 jours, et la date du dernier ;
- les échecs Kerberos des cinq minutes qui l’ont précédé ;
- le dernier poste appelant, avec un bouton pour l’ouvrir dans WAPT ;
- la session ouverte par ce compte sur ce poste, si WAPT l’a relevée, avec la date du relevé, et les autres postes où il en a une.

Un nom porté par deux postes du relevé se dit, et aucun ne s’ouvre. Un poste absent du relevé garde son nom, sans bouton. **Déverrouiller le compte utilisateur** suit la synthèse, avec sa confirmation. **Vérifier la dernière connexion** vient juste après et donne la date de chaque contrôleur.

## Prise d’appel

Première entrée du groupe **Parc**. Un seul champ : un nom, un identifiant, un téléphone, une adresse e-mail ou un poste.

1. Pendant la frappe, la liste montre les postes du relevé déjà chargé. **Entrée** cherche aussi dans l’annuaire. Une adresse IP, une adresse MAC ou un UUID ne se cherche que dans le parc.
2. Un identifiant ou un nom de poste exact ouvre sa fiche, même s’il figure aussi dans beaucoup d’autres noms. Plusieurs réponses : la liste, sans choisir. Aucune : les noms proches, sans choisir non plus.
3. À gauche, la personne : état, verrouillage, âge du mot de passe et échéance, fin du compte, dernière connexion, groupes directs. Un compte verrouillé lit ses verrouillages tout seul.
4. À droite, ses postes : contact, connexion, erreurs, tâches, paquets à installer. Le poste appelant s’ajoute, marqué **Poste appelant**. Les erreurs et la file se lisent seules sur trois postes au plus, le poste appelant d’abord. Pour les suivants, cliquez sur **Lire les erreurs et la file**.
5. Sous chaque bloc, les gestes : déverrouiller, réinitialiser, contrôler le réseau, débloquer, file et journaux. **Autres gestes** ouvre le même menu que le clic droit.

Chaque bloc se lit à son rythme et dit son heure de lecture. Un refus reste dans son bloc, avec **Réessayer**, et les autres continuent. Au clavier, une annulation ou une lecture vous laisse sur le même bouton. Déverrouiller ou réinitialiser relit d’abord le compte, puis ouvre la confirmation habituelle. L’écran ne change pas et la fiche se relit après l’action. Le diagnostic reste affiché, pour la note.

Quand le parc s’actualise, l’appel reste ouvert. La fiche et les postes se relisent, à votre retour si vous êtes sur un autre écran. Le journal ne se relit que si le compte s’est verrouillé de nouveau. **Relire** redemande tout.

Un poste dont l’UUID manque ou se retrouve sur deux fiches ne montre ni erreurs ni file : elles viendraient peut-être d’une autre fiche. La console le dit.

**Note pour le ticket**, en bas, reprend ce qui a été lu. Le nom, le téléphone, l’adresse e-mail et les noms de postes n’y entrent que si vous cochez leur case. Rien n’est envoyé : vous copiez l’aperçu.

**Nouvel appel** vide l’écran. La déconnexion aussi. **Masquer** efface la note préparée.

## Ctrl + K

| À taper | Résultat |
| --- | --- |
| `ping PC01`, `PC01 logiciels` | Le geste sur ce poste, au début ou à la fin |
| `déverrouiller camille` | Le geste sur les comptes trouvés dans l’annuaire |
| `groupes ad accueil`, `comptes dupont` | Les groupes, les comptes |
| `paquets firefox` | Les paquets du dépôt |
| `sites`, `Nord` | Les sites du parc |
| `menu contextuel` | Le réglage qui porte ce nom |
| un lien copié | La cible, relue avant de s’ouvrir |

- **Tab** ou le clic droit montre tous les gestes du résultat. **Échap** y revient. Un geste impossible reste visible et dit pourquoi.
- Le parc répond tout de suite. L’annuaire et le dépôt ne sont lus que si vous choisissez **Chercher … dans l’annuaire** ou **dans le dépôt**.
- Rien ne part de cette boîte. Un geste ouvre son écran, son aperçu ou sa confirmation.
- Vide, elle propose les vues récentes, les six derniers postes ouverts et vos huit dernières recherches. Une recherche compte dès que vous ouvrez un résultat ou interrogez l’annuaire ou le dépôt. La déconnexion et **Masquer** les effacent. Rien n’est écrit sur le disque.

## Copier le lien

- **Un poste** : clic droit dans Postes, **Autres gestes** dans la prise d’appel ou Tab dans Ctrl + K, puis **Copier le lien**.
- **Une recherche** : le bouton **Copier le lien** à côté de **Effacer** dans Postes. Le lien reprend le texte et les menus placés à côté. Les filtres de colonne et le groupe ouvert ne passent pas, et la console le dit.
- **Une fiche AD** : le bouton **Copier le lien** en tête de la fiche d’un compte, d’un groupe ou d’un ordinateur.

Le lien est une commande, par exemple :

```
waptext-cli.exe open poste P990001AA123001
waptext-cli.exe open recherche site~3A~22AA~22+statut~3Aerreur
waptext-cli.exe open fiche compte 11111111-2222-4333-8444-555555555555
waptext-cli.exe open Postes
```

Votre collègue le colle dans **Ctrl + K**, dans la **Console**, ou dans une invite de commandes ouverte dans le dossier de WAPTEXT. `WAPTEXT.exe --open poste P990001AA123001` fait la même chose dans un raccourci.

- Sa console relit la cible avec sa session et ses droits. Un poste absent, renommé ou en double affiche un message, et rien ne s’ouvre.
- Sans parc chargé, le lien attend et propose **Charger le parc**.
- Un lien ne porte ni serveur, ni compte, ni mot de passe, ni action. Windows ne connaît aucun protocole WAPTEXT.

## Réglages

Réglages → Fonctionnalités :

| Fonction | Ce qu’elle coupe |
| --- | --- |
| Prise d’appel | La vue, ses lectures et le geste « Prise d’appel » |
| Diagnostic des verrouillages | La lecture des journaux, partout |
| Comptes et groupes de l’annuaire dans Ctrl + K | La recherche dans l’annuaire depuis Ctrl + K |
| Verbes et gestes dans Ctrl + K | Les verbes et Tab |
| Postes ouverts et recherches récentes dans Ctrl + K | La mémoire de la session |
| Liens vers un poste, une recherche ou une fiche | Le bouton, le geste, la commande `open` avec une cible et l’argument `--open` |

Rust refuse aussi ces demandes, d’où qu’elles viennent.

## Limites

- Lire le journal Sécurité demande un droit sur le contrôleur lu. Sans lui, le bloc dit le refus et la fiche reste utilisable. Il ne montre que ce que ce contrôleur a noté et conservé.
- L’annuaire se cherche dans le périmètre de la console. **Aucune réponse** ne prouve pas qu’un compte n’existe pas ailleurs.
- Le poste appelant est celui que le contrôleur a noté. Un relais, un serveur ou un téléphone peut porter un autre nom.
- La dernière connexion de la fiche est celle que l’annuaire réplique. Elle peut avoir jusqu’à quatorze jours de retard. **Dernière connexion par contrôleur** donne la date de chaque contrôleur lu, seize au plus. La plus récente est la bonne si tous ont répondu.
- Une commande `open` ouvre une nouvelle fenêtre. Si WAPTEXT est déjà ouvert, collez plutôt le lien dans Ctrl + K.
- Une recherche de téléphone compare les numéros écrits dans l’annuaire. Un poste interne se cherche avec ses derniers chiffres, trois au moins.

## Rejouer sans domaine

```
cargo test --manifest-path Rust/Cargo.toml --locked
node Tests/test-prise.js
node Tests/test-rapide.js
node Tests/test-liens.js
WX_SCENARIO=verrouillage,appel node Tests/test-recette-ad.js
```

Les deux derniers scénarios jouent la vraie page et le vrai contrôleur Rust sur un annuaire fictif : compte verrouillé par un poste, homonyme, faute de frappe, déverrouillage confirmé puis relu.

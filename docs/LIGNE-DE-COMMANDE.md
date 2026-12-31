# Ligne de commande et console

`waptext-cli.exe` répond aux mêmes questions que l’onglet **Console**, depuis une invite ou un script. Il lit et simule. Il n’envoie rien aux postes, au serveur WAPT ni à l’annuaire.

## Choisir la source

| Option | Source |
| --- | --- |
| `--demo` | 2 844 postes fictifs, sans réseau. Pour essayer une commande ou un script. |
| `--sso` | Le parc du serveur configuré, lu avec la session Windows en cours. |
| aucune | Rien n’est lu. Suffit pour `help`, `config` ou `list.convert`. |

~~~text
waptext-cli.exe --demo hosts.count
waptext-cli.exe --sso hosts.stats status
waptext-cli.exe --sso --eval "hosts.count(); sites.errors();"
waptext-cli.exe --sso --stdin < Banc\Recettes\02-erreurs-joignables.wx
~~~

La ligne de commande ne prend ni compte, ni mot de passe, ni adresse de serveur.

## Vérifier le poste avant un script

~~~text
waptext-cli.exe --check
waptext-cli.exe --sso --check
~~~

Quatre lignes : client WAPT, profil, certificat et serveur. Chacune dit **bon**, **à vérifier** ou **refusé**, avec sa raison. Un client absent n’empêche pas de lire le parc. Aucun compte n’est envoyé. Avec `--sso`, une cinquième ligne ouvre la session Windows et compte les fiches.

`--config` contrôle le fichier maître et compte les sites, sans afficher leur contenu. `config` donne la même réponse depuis la console.

## Lire le résultat

| Sortie | Contenu |
| --- | --- |
| texte | Une phrase et les premières lignes, pour la lecture. |
| `--json` | `ok`, `data` et `error`. Chaque réponse est dans `data.outputs`, avec `name`, `text` et ses lignes dans `rows`, `groups` ou `waves`. |
| `--csv` | Un seul tableau, séparé par des points-virgules, avec toutes les lignes trouvées. |

`--limit 200` fixe le nombre de fiches détaillées, 50 au départ et 20 000 au plus. Le total annoncé ne change pas.

Un tableau CSV garde ses colonnes d’une version à l’autre, même quand une donnée manque sur tout le parc. Il est en UTF-8, sans marque d’ordre des octets. Une cellule qui commence comme une formule est précédée d’une apostrophe.

| Commande | Colonnes |
| --- | --- |
| `hosts.find`, `hosts.empty` | les champs de `fields`, dans le même ordre |
| `hosts.silent` | `days`, puis les champs |
| `hosts.duplicates` | `shared`, `value`, puis les champs |
| `hosts.compare` | `field`, `left`, `right`, `state` |
| `hosts.show` | `field`, `value` |
| `hosts.count` | `count`, `total` |
| `hosts.stats`, `sites.list` | `value`, `count` |
| `sites.errors` | `site`, `error`, `upgrade`, `total` |
| `fields.empty` | `field`, `missing`, `total` |
| `selection.audit` | `state`, `count` |
| `waves.plan` | `title`, `size`, `sites` |
| `campaign.plan` | `title`, `size`, `sites`, `actions` |
| `--check` | `step`, `state`, `detail` |

## Codes de sortie

| Code | Sens | Exemple |
| --- | --- | --- |
| 0 | Réussite | |
| 1 | Lecture de l’entrée ou écriture de la sortie impossible | sortie fermée |
| 2 | Option ou syntaxe incorrecte | `--limit 0`, guillemet oublié |
| 3 | Serveur, certificat ou session refusés | délai dépassé, compte sans droit |
| 4 | Commande refusée ou sans réponse possible | commande inconnue, fichier maître illisible |

Avec `--json`, un échec reprend ce nombre dans `code`. `cause` précise un refus du serveur : `denied`, `limited`, `timeout`, `network`, `tls`, `server` ou `unreadable`. Un `--check` refusé garde ses étapes dans `data.rows`.

## Dans un script PowerShell

~~~powershell
[Console]::OutputEncoding = [Text.UTF8Encoding]::new()
$reponse = & .\waptext-cli.exe --sso --json hosts.silent 30 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw $reponse.error }
$reponse.data.outputs[0].rows | Select-Object name, site, days

& .\waptext-cli.exe --sso --csv hosts.find status ERROR | ConvertFrom-Csv -Delimiter ';'
~~~

La première ligne évite les accents abîmés : PowerShell lit sinon la sortie dans l’ancien jeu de caractères de Windows. Pour ouvrir un tableau dans Excel, préférez l’export d’un écran de la console, ou enregistrez la sortie avec `Out-File parc.csv -Encoding utf8`.

## Nouvelles questions sur le parc

| Commande | Réponse |
| --- | --- |
| `hosts.compare PC-01 PC-02` | Les champs qui diffèrent entre deux fiches. |
| `hosts.duplicates` | Les fiches qui partagent un UUID, un nom ou un DNS. Un UUID absent ou générique n’est pas un doublon. |
| `hosts.empty contact site VA` | Les fiches où un champ est vide. |
| `fields.empty` | Le nombre de valeurs vides par champ. Un champ absent de tout le relevé est dit inconnu, pas vide. |
| `hosts.silent 30` | Les postes sans contact depuis plus de 30 jours, les plus anciens d’abord. Les postes sans date de contact sont comptés à part. |
| `sites.errors` | Par site, les postes dont un paquet est en erreur ou à mettre à jour. |
| `campaign.plan "paquet-a paquet-b" 5 50 sites` | Les vagues d’une campagne de 1 à 12 paquets sur les postes joignables. Les paquets ne sont comparés ni au catalogue ni aux postes. |

Les critères `champ motif` s’ajoutent à la fin et se cumulent : `hosts.silent 30 site VA os "Windows 10*"`.

## Rouvrir un poste, une recherche ou une fiche

`open` suivi d’une cible ouvre la console sur cette cible. Rien n’est envoyé.

~~~text
waptext-cli.exe open poste P990001AA123001
waptext-cli.exe open recherche site~3A~22AA~22+statut~3Aerreur
waptext-cli.exe open fiche compte 11111111-2222-4333-8444-555555555555
~~~

**Copier le lien** prépare cette commande, avec les caractères spéciaux déjà codés. La console relit la cible avec votre session avant de l’ouvrir. Une nouvelle fenêtre s’ouvre : si WAPTEXT est déjà lancé, collez plutôt la commande dans **Ctrl + K**. Voir [Copier le lien](RECHERCHE-ET-LIENS.md#copier-le-lien).

## Dans l’onglet Console

**Tab** complète une commande, puis un champ, puis une valeur. Les valeurs proposées viennent du relevé affiché, la plus fréquente d’abord. Appuyez encore pour passer à la suivante. Aucun nom de poste, UUID ni date n’est proposé.

**Garder l’historique sur ce PC** est décoché au départ. Une fois coché, les 80 dernières commandes réussies reviennent au lancement suivant, pour le même serveur et le même compte WAPT. Windows chiffre le fichier pour votre session. Une ligne qui contient un mot comme « password », « mdp » ou « token » n’est jamais gardée. Décocher la case efface le fichier. **Effacer** et **Ctrl L** le vident.

Pour retirer cette possibilité, décochez **Historique de la console gardé sur ce PC** dans **Configuration → Réglages et transferts → Fonctionnalités**.

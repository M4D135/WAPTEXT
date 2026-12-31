//! Registre commun à la WebView et au client de ligne de commande.
//! Pas d'invocation générique, de chemin de fichier ni de requête libre.
//! Les effets d'interface ne sont transmis qu'après réussite du programme entier.
use crate::{command_lang, lien, string, TOOLS};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const FIELDS: &[(&str, &str)] = &[
    ("name", "name"),
    ("fqdn", "fqdn"),
    ("uuid", "uuid"),
    ("site", "businessSite"),
    ("ad", "site"),
    ("origin", "siteOrigin"),
    ("issue", "siteIssue"),
    ("ou", "ou"),
    ("service", "serviceCode"),
    ("town", "siteTown"),
    ("place", "siteName"),
    ("agent", "version"),
    ("os", "os"),
    ("model", "model"),
    ("status", "status"),
    ("audit", "audit"),
    ("online", "reachable"),
    ("contact", "contact"),
    ("inventory", "inventory"),
];
struct Spec {
    name: &'static str,
    usage: &'static str,
    summary: &'static str,
    example: &'static str,
    min: usize,
    max: usize,
    cli: bool,
    data: bool,
}
macro_rules! op {
    ($name:literal,$usage:literal,$doc:literal,$ex:literal,$min:expr,$max:expr,$cli:expr,$data:expr) => {
        Spec {
            name: $name,
            usage: $usage,
            summary: $doc,
            example: $ex,
            min: $min,
            max: $max,
            cli: $cli,
            data: $data,
        }
    };
}
const SPECS:&[Spec]=&[
op!("help","help [commande]","Affiche la syntaxe et les exemples. Les variables let sont locales à la saisie.","help hosts.find",0,1,true,false),
op!("commands","commands [mot]","Recherche une commande par nom ou description.","commands hosts",0,1,true,false),
op!("version","version","Affiche la version et le contexte d’exécution.","version()",0,0,true,false),
op!("pages","pages","Liste les identifiants des écrans ouvrables dans la console graphique.","pages()",0,0,true,false),
op!("open","open écran | poste nom | recherche texte | fiche type identifiant","Ouvre un écran, ou un lien copié dans WAPTEXT dont la cible est relue. Ne valide aucune opération. Avec waptext-cli.exe, ouvre la fenêtre WAPTEXT. Utilisez pages pour les écrans.","open poste P990001VA101001",1,3,false,false),
op!("waves.plan","waves.plan pilote taille sites|group|order [champ motif …]","Simule les vagues sur les joignables. Modes sites équilibrés, group séparés ou order dans l’ordre du relevé. Aucun envoi ni changement de sélection.",r#"waves.plan(5,50,"sites","status","ERROR");"#,3,11,true,true),
op!("whoami","whoami","Affiche l’identité de lecture WAPT de cette session.","whoami()",0,0,true,false),
op!("clear","clear","Efface les résultats de la console graphique.","clear()",0,0,false,false),
op!("fields","fields","Liste les champs utilisables pour rechercher, filtrer et regrouper.","fields()",0,0,true,false),
op!("selection.audit","selection.audit [champ motif …]","Vérifie les identités sur tout le parc et la joignabilité du groupe filtré. Ne présume ni droits ni installation.","selection.audit site VA",0,8,true,true),
op!("hosts.count","hosts.count [champ motif …]","Compte les fiches du parc. Les paires de critères se cumulent avec ET.","hosts.count status ERROR",0,8,true,true),
op!("hosts.find","hosts.find motif | champ motif …","Cherche un nom ou des champs. * remplace plusieurs caractères, ? un seul. Affiche les 50 premières fiches et le total.",r#"hosts.find("name","P*");"#,1,8,true,true),
op!("hosts.show","hosts.show nom_ou_uuid","Consulte la fiche synthétique d’un nom, DNS ou UUID exact et unique.","hosts.show P990001VA101001",1,1,true,true),
op!("hosts.stats","hosts.stats champ [champ motif …]","Répartition sur toutes les fiches filtrées, jusqu’à 100 groupes détaillés.","hosts.stats status",1,9,true,true),
op!("hosts.filter","hosts.filter champ motif …","Ouvre les fiches correspondantes dans Postes, toutes pages confondues, sans les cocher.",r#"let s = "VA"; hosts.filter("site",s);"#,2,8,false,true),
op!("sites.list","sites.list [champ motif …]","Compte les fiches par site métier, même en présence du site AD par défaut.","sites.list()",0,8,true,true),
op!("report","report numéro","Prépare un rapport existant dans Requêtes WAPT. L’exécution reste manuelle.","report(24);",1,1,false,false),
op!("list.convert","list.convert texte","Convertit une liste de noms en filtre WAPT et dédoublonne sans contacter le serveur.",r#"list.convert("PC-01 PC-02 PC-01");"#,1,1,true,false),
];
pub(crate) fn known(name: &str) -> bool {
    SPECS.iter().any(|s| s.name.eq_ignore_ascii_case(name))
}
#[cfg(test)]
pub(crate) fn names() -> Vec<&'static str> {
    SPECS.iter().map(|s| s.name).collect()
}
fn help(s: &Spec) -> String {
    format!(
        "{}\n{}\nExemple    {}\n{}{}",
        s.usage,
        s.summary,
        s.example,
        if s.cli {
            "Console et CLI"
        } else {
            "Console graphique"
        },
        if s.data {
            " · inventaire requis · voir fields"
        } else {
            ""
        }
    )
}
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(512)
        .collect()
}
fn prop(h: &Value, field: &str) -> String {
    if field == "reachable" {
        return crate::insights::reach(&h[field]).into();
    }
    clean(string(&h[field]))
}
fn key(name: &str) -> Result<&'static str, String> {
    FIELDS
        .iter()
        .find(|f| f.0.eq_ignore_ascii_case(name))
        .map(|f| f.1)
        .ok_or("Champ inconnu. Saisissez fields.".into())
}
fn glob(p: &[char], value: &str) -> bool {
    let s: Vec<char> = value.to_lowercase().chars().collect();
    let (mut i, mut j, mut resume, mut last) = (0, 0, None, 0);
    while j < s.len() {
        if p.get(i) == Some(&'*') {
            i += 1;
            resume = Some(i);
            last = j
        } else if p.get(i) == Some(&'?') || p.get(i) == Some(&s[j]) {
            i += 1;
            j += 1
        } else if let Some(at) = resume {
            last += 1;
            j = last;
            i = at
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}
fn matched(hosts: &[Value], args: &[String]) -> Result<Vec<usize>, String> {
    if args.len() % 2 != 0 {
        return Err("Indiquez un champ et un motif pour chaque critère.".into());
    }
    let mut rules = Vec::new();
    for pair in args.chunks_exact(2) {
        if pair[1].len() > 128 {
            return Err("Motif limité à 128 octets.".into());
        }
        rules.push((
            key(&pair[0])?,
            pair[1].to_lowercase().chars().collect::<Vec<_>>(),
        ));
    }
    Ok(hosts
        .iter()
        .enumerate()
        .filter(|(_, h)| rules.iter().all(|(k, p)| glob(p, &prop(h, k))))
        .map(|(i, _)| i)
        .collect())
}
fn host_op(
    name: &str,
    args: &[String],
    hosts: &[Value],
    out: &mut Value,
) -> Result<String, String> {
    if name == "hosts.show" {
        let id = args[0].trim();
        if id.is_empty() {
            return Err("Nom ou UUID requis.".into());
        }
        let mut matches = hosts.iter().filter(|h| {
            ["name", "fqdn", "uuid"]
                .iter()
                .any(|k| string(&h[k]).eq_ignore_ascii_case(id))
        });
        let h = matches.next().ok_or("Fiche absente de cet inventaire.")?;
        if matches.next().is_some() {
            return Err("Plusieurs fiches correspondent. Utilisez un UUID unique.".into());
        }
        let mut data = json!({});
        let mut lines = vec![];
        for (label, k) in FIELDS {
            let v = prop(h, k);
            if !v.is_empty() {
                lines.push(format!("{label:<11} {v}"));
                data[*label] = json!(v)
            }
        }
        out["host"] = data;
        return Ok(lines.join("\n"));
    }
    let mut group = None;
    let named;
    let filters = match name {
        "hosts.stats" => {
            group = Some(key(&args[0])?);
            &args[1..]
        }
        "sites.list" => {
            group = Some("businessSite");
            args
        }
        "hosts.find" if args.len() == 1 => {
            named = ["name".to_owned(), args[0].clone()];
            &named[..]
        }
        _ => args,
    };
    let ids = matched(hosts, filters)?;
    let count = ids.len();
    out["count"] = json!(count);
    let mut s = format!("{count} / {} fiches", hosts.len());
    if name == "selection.audit" {
        let states = crate::selection::classify(hosts);
        let mut totals = json!({"ambiguous":0,"invalid":0,"offline":0,"unknown":0,"ready":0});
        for &i in &ids {
            let code = states[i].code();
            totals[code] = json!(totals[code].as_u64().unwrap_or(0) + 1);
        }
        s += &format!(" · {} éligibles · {} ambiguës · {} invalides · {} hors ligne · {} sans état",
            totals["ready"],totals["ambiguous"],totals["invalid"],totals["offline"],totals["unknown"]);
        out["eligibility"] = totals;
    } else if let Some(k) = group {
        let mut groups = BTreeMap::<String, usize>::new();
        for &i in &ids {
            let mut val = prop(&hosts[i], k);
            if val.is_empty() {
                val = "Non renseigné".into()
            }
            *groups.entry(val).or_default() += 1;
        }
        let mut ordered: Vec<_> = groups.into_iter().collect();
        ordered.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        out["totalGroups"] = json!(ordered.len());
        out["groups"] = json!(ordered
            .iter()
            .take(100)
            .map(|(k, n)| json!({"value":k,"count":n}))
            .collect::<Vec<_>>());
        for (k, n) in ordered.iter().take(100) {
            s += &format!("\n{n:>6}   {k}")
        }
        if ordered.len() > 100 {
            s += &format!("\n100 groupes affichés sur {}.", ordered.len())
        }
    } else if name == "hosts.filter" {
        if count == 0 {
            return Err("Aucun résultat. La vue actuelle est conservée.".into());
        }
        out["kind"] = json!("filter");
        out["indices"] = json!(ids);
    } else if name == "hosts.find" {
        let mut rows = vec![];
        for i in ids.iter().take(50) {
            let h = &hosts[*i];
            let n = prop(h, "name");
            let st = prop(h, "status");
            let site = prop(h, "businessSite");
            s += &format!("\n{n:<16} {st:<12} {site}");
            rows.push(json!({"name":n,"status":st,"site":site,"uuid":prop(h,"uuid")}));
        }
        if count > 50 {
            s += "\nAperçu de 50 fiches. Affinez ou utilisez hosts.filter dans l’interface."
        }
        out["rows"] = json!(rows);
    }
    Ok(s)
}
fn preview_waves(
    args: &[String],
    hosts: &[Value],
    revision: u64,
    out: &mut Value,
) -> Result<String, String> {
    let n = |s: &str| s.parse::<u32>().map_err(|_| "Taille de lot incorrecte.");
    let ids = matched(hosts, &args[3..])?;
    let plan = crate::waves::prepare(
        &json!({"revision":revision,"indices":ids,"mode":args[2],"pilot":n(&args[0])?,"size":n(&args[1])?,"online":true}),
        hosts,
        revision,
    )?;
    let mut summary = vec![];
    let count = |v: &Value| v.as_array().map_or(0, Vec::len);
    let (excluded, offline) = (count(&plan["excluded"]), count(&plan["offline"]));
    let waves = plan["waves"].as_array().ok_or("Plan indisponible.")?;
    let mut s=format!("Simulation · {} vagues · {} retenus sur {} · {offline} hors ligne ou inconnus · {excluded} identités à vérifier",waves.len(),ids.len()-excluded-offline,ids.len());
    for (i, w) in waves.iter().enumerate() {
        let title = string(&w["title"]);
        let size = count(&w["indices"]);
        summary.push(json!({"title":title,"size":size,"sites":w["sites"]}));
        if i < 30 {
            s += &format!("\n{title}    {size} postes · {} sites", w["sites"]);
        }
    }
    if waves.len() > 30 {
        s += "\nAperçu des 30 premières vagues. Détail en JSON.";
    }
    out["waves"] = json!(summary);
    out["offline"] = json!(offline);
    out["excluded"] = json!(excluded);
    out["count"] = json!(ids.len());
    Ok(s)
}
pub fn run(
    line: &str,
    hosts: &[Value],
    revision: u64,
    owner: Option<&Value>,
    cli: bool,
) -> Result<Value, String> {
    run_with(line, hosts, revision, owner, cli, &|_| false)
}
pub fn run_with(
    line: &str,
    hosts: &[Value],
    revision: u64,
    owner: Option<&Value>,
    cli: bool,
    off: &dyn Fn(&str) -> bool,
) -> Result<Value, String> {
    let calls = command_lang::parse(line)?;
    let mut outputs = Vec::new();
    let mut bytes = 0;
    let mut reads = 0;
    for (i, c) in calls.iter().enumerate() {
        let spec = SPECS
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(&c.name))
            .ok_or("Commande inconnue. Utilisez commands ou help.")?;
        if cli && !spec.cli {
            return Err("Cette commande nécessite l’onglet Console.".into());
        }
        // La ligne de commande ne fait que lire. Une commande ajoutée plus tard
        // y reste refusée tant qu’elle n’est pas classée parmi les lectures.
        if cli && !crate::garde::command(spec.name) {
            return Err(crate::garde::REFUSED.into());
        }
        // Mêmes interrupteurs que les pages et boutons remplacés par ces commandes.
        let switches: &[&str] = match spec.name {
            "waves.plan" => &["waves", "Lots"],
            "list.convert" => &["names"],
            "open" if c.args.len() > 1 => &["links"],
            _ => &[],
        };
        if switches.iter().any(|id| off(id)) {
            return Err("Fonction désactivée dans la configuration.".into());
        }
        if !(spec.min..=spec.max).contains(&c.args.len()) {
            return Err(format!("Instruction {} · {} argument(s), attendu {} à {}. {}. Exemple    {}",
                i + 1, c.args.len(), spec.min, spec.max, spec.usage, spec.example));
        }
        if !spec.cli && i + 1 != calls.len() && spec.name != "clear" {
            return Err("Placez la navigation en dernière instruction.".into());
        }
        if spec.data {
            if revision == 0 || owner.is_none() {
                return Err("Chargez le parc dans WAPT. En CLI, utilisez --sso ou --demo.".into());
            }
            reads += 1;
            if reads > 6 {
                return Err("Limite de six consultations du parc par saisie.".into());
            }
        }
        let args = &c.args;
        let arg = args.first().map(|s| s.as_str()).unwrap_or_default();
        let mut o = json!({"name":spec.name,"kind":"text"});
        let text=match spec.name{
 "help" if arg.is_empty()=>format!("WAPTEXT · {} commandes\nhelp nom    ·    commands mot    ·    fields\nSyntaxe classique ou appels avec parenthèses.\nlet site = \"VA\"; hosts.stats(\"status\", \"site\", site);\nLes motifs acceptent * et ? sans distinction de casse.\nAucun mot de passe dans la console.",SPECS.len()),
 "help"=>help(SPECS.iter().find(|s|s.name.eq_ignore_ascii_case(arg)).ok_or("Aide inconnue. Utilisez commands.")?),
 "commands"=>{let needle=arg.to_lowercase(); SPECS.iter().filter(|s|s.name.contains(&needle)||s.summary.to_lowercase().contains(&needle)).map(|s|format!("{:<15} {}{}",s.name,s.summary,if s.cli{""}else{" [GUI]"})).collect::<Vec<_>>().join("\n")},
 "version"=>format!("WAPTEXT {} · Rust · {}",env!("CARGO_PKG_VERSION"),if cli{"CLI"}else{"WebView2"}),
 "pages"=>TOOLS.join(" · "),
 "fields"=>format!("Paires champ + motif, cumulées avec ET. Utilisez * pour plusieurs caractères, ? pour un. Entre guillemets, une chaîne vide recherche les valeurs manquantes.\n{}",FIELDS.iter().map(|p|p.0).collect::<Vec<_>>().join(" · ")),
 "clear"=>{o["kind"]=json!("clear");String::new()},
 "whoami"=>owner.map(|x|format!("WAPT · {}",clean(string(&x["user"])))).unwrap_or_else(||"Aucune session WAPT.".into()),
 "open"=>{let link=lien::target(&args.iter().map(String::as_str).collect::<Vec<_>>())?;if let lien::Link::Page(page)=link{o["kind"]=json!("open");o["page"]=json!(page)}else{o["kind"]=json!("link");o["link"]=json!(link.to_string())}format!("Ouvrir {link}")},
 "report"=>{if arg.is_empty()||arg.len()>9||arg.starts_with('0')||!arg.bytes().all(|c|c.is_ascii_digit()){return Err("Numéro de rapport attendu, de 1 à 999999999.".into())}o["kind"]=json!("report");o["arg"]=json!(arg);format!("Rapport {arg} à vérifier avant exécution.")},
 "list.convert"=>{let data=crate::liste::convert(&json!({"text":arg.replace(' ',"\n"),"dedupe":true,"detect":true}))?;let s=format!("{}\n{} noms · {} doublons · {} rejets", string(&data["value"]),data["count"],data["duplicates"],data["invalid"]);o["list"]=data;s},
 "waves.plan"=>preview_waves(args,hosts,revision,&mut o)?,
 _ if spec.data=>host_op(spec.name,args,hosts,&mut o)?,
 _=>return Err("Commande non disponible.".into())
 };
        o["text"] = json!(text);
        bytes += o.to_string().len();
        if bytes > 1024 * 1024 {
            return Err("Résultat trop volumineux. Réduisez le nombre de commandes.".into());
        }
        outputs.push(o);
    }
    let commands=SPECS.iter().map(|s|json!({"name":s.name,"usage":s.usage,"summary":s.summary,"example":s.example,"cli":s.cli})).collect::<Vec<_>>();
    Ok(json!({"commands":commands,"outputs":outputs,"revision":revision}))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn eval(line: &str) -> Result<Value, String> {
        run(
            line,
            &[
                json!({"name":"PC-01","uuid":"abc","status":"OK","businessSite":"VA","site":"Default-First-Site-Name","password":"invisible"}),
                json!({"name":"PC-02","status":"ERROR","businessSite":"AM"}),
            ],
            3,
            Some(&json!({"user":"demo"})),
            false,
        )
    }
    #[test]
    fn all_examples_parse() {
        for s in SPECS {
            command_lang::parse(s.example).unwrap();
            assert!(eval(&format!("help {}", s.name)).is_ok())
        }
    }
    #[test]
    fn multi() {
        let d=eval(r#"let s="va"; hosts.count("site",s); hosts.stats("status"); hosts.filter("name","PC-0?", "status","ER*");"#).unwrap();
        assert_eq!(d["outputs"][0]["count"], 1);
        assert_eq!(d["outputs"][1]["groups"].as_array().unwrap().len(), 2);
        assert_eq!(d["outputs"][2]["indices"], json!([1]));
        assert_eq!(d["revision"], 3)
    }
    #[test]
    fn navigation() {
        assert_eq!(
            eval(r#"let p="Postes"; open(p);"#).unwrap()["outputs"][0]["page"],
            "Postes"
        );
        assert_eq!(eval("report(24)").unwrap()["outputs"][0]["arg"], "24");
        let link = &eval("open Poste PC-01").unwrap()["outputs"][0];
        assert_eq!((&link["kind"], &link["link"]), (&json!("link"), &json!("poste PC-01")));
        assert_eq!(
            eval("list.convert(\"PC-01 PC-02 PC-01\")").unwrap()["outputs"][0]["list"]["count"],
            2
        )
    }
    /// La même liste sert aux suites de la page et au contrôle du paquet Windows.
    #[test]
    fn published_list_is_the_registry() {
        let published: Value =
            serde_json::from_str(include_str!("../../Tests/commandes.json")).unwrap();
        assert_eq!(eval("help").unwrap()["commands"], published);
    }
    #[test]
    fn restrictions() {
        for x in [
            "open System",
            "open restart PC-01",
            "open poste \"PC-01; calc\"",
            "open(\"Postes\");whoami()",
            "report 0",
            "report 01",
            "hosts.filter username any",
            "hosts.count status",
            "hosts.stats password",
            "whoami(); restart(\"PC-01\");",
            "hosts.show PC-*",
            "hosts.show \"\"",
        ] {
            assert!(eval(x).is_err(), "{x}")
        }
        assert!(run("hosts.count", &[], 0, None, false).is_err());
        assert!(run("open Postes", &[], 0, None, true).is_err());
        assert!(!eval("hosts.show abc")
            .unwrap()
            .to_string()
            .contains("invisible"))
    }
    #[test]
    fn all_pages() {
        let a = vec![json!({"name":"DEMO","businessSite":"VA"}); 2844];
        let o = run("hosts.filter site va", &a, 5, Some(&json!({})), false).unwrap();
        assert_eq!(o["outputs"][0]["indices"].as_array().unwrap().len(), 2844);
        assert!(run("hosts.show DEMO", &a, 5, Some(&json!({})), false).is_err());
    }
}

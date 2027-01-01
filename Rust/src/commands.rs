//! Registre commun à la WebView et au client de ligne de commande.
//! Pas d'invocation générique, de chemin de fichier ni de requête libre.
//! Les effets d'interface ne sont transmis qu'après réussite du programme entier.
#[cfg(any(windows, test))]
pub(crate) mod memoire;
mod parc;
pub(crate) mod sortie;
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
/// Champs propres à un poste ou à un instant : aucune valeur fréquente à proposer.
const SINGULAR: [&str; 5] = ["name", "fqdn", "uuid", "contact", "inventory"];
/// Fiches détaillées dans une réponse, sauf demande contraire en ligne de commande.
pub(crate) const PREVIEW: usize = 50;
/// Relevé lu par une saisie et longueur des listes rendues.
pub(crate) struct Lecture<'a> {
    pub hosts: &'a [Value],
    pub revision: u64,
    pub owner: Option<&'a Value>,
    pub cli: bool,
    pub rows: usize,
}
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
op!("commands.log","commands.log","Journal local des lectures partagées","commands.log()",0,0,true,false),
op!("inventory.count","inventory.count","Nombre de postes du relevé visible","inventory.count()",0,0,true,true),
op!("inventory.summary","inventory.summary","Comptages par état WAPT, sans identité de poste","inventory.summary()",0,0,true,true),
op!("workspace.sections","workspace.sections","Identifiants des écrans ouverts au profil","workspace.sections()",0,0,true,true),
op!("open","open écran | poste nom | recherche texte | fiche type identifiant","Ouvre un écran, ou un lien copié dans WAPTEXT dont la cible est relue. Ne valide aucune opération. Avec waptext-cli.exe, ouvre la fenêtre WAPTEXT. Utilisez pages pour les écrans.","open poste P990001VA101001",1,3,false,false),
op!("config","config","Contrôle le fichier maître et compte les sites, sans afficher leur contenu.","config()",0,0,true,false),
op!("waves.plan","waves.plan pilote taille sites|group|order|one [champ motif …]","Simule les vagues sur les joignables. Modes sites équilibrés, group séparés, order dans l’ordre du relevé ou one pour un poste par site. Aucun envoi ni changement de sélection.",r#"waves.plan(5,50,"sites","status","ERROR");"#,3,11,true,true),
op!("campaign.plan","campaign.plan paquets pilote taille sites|group|order|one [champ motif …]","Simule une campagne de 1 à 12 paquets sur les postes joignables. Les paquets ne sont comparés ni au catalogue ni aux postes. Aucun envoi.",r#"campaign.plan("demo-outil demo-lecteur",5,50,"sites","site","VA");"#,4,12,true,true),
op!("whoami","whoami","Affiche l’identité de lecture WAPT de cette session.","whoami()",0,0,true,false),
op!("clear","clear","Efface les résultats de la console graphique.","clear()",0,0,false,false),
op!("fields","fields","Liste les champs utilisables pour rechercher, filtrer et regrouper.","fields()",0,0,true,false),
op!("selection.audit","selection.audit [champ motif …]","Vérifie les identités sur tout le parc et la joignabilité du groupe filtré. Ne présume ni droits ni installation.","selection.audit site VA",0,8,true,true),
op!("hosts.count","hosts.count [champ motif …]","Compte les fiches du parc. Les paires de critères se cumulent avec ET.","hosts.count status ERROR",0,8,true,true),
op!("hosts.find","hosts.find motif | champ motif …","Cherche un nom ou des champs. * remplace plusieurs caractères, ? un seul. Affiche les 50 premières fiches et le total.",r#"hosts.find("name","P*");"#,1,8,true,true),
op!("hosts.show","hosts.show nom_ou_uuid","Consulte la fiche synthétique d’un nom, DNS ou UUID exact et unique.","hosts.show P990001VA101001",1,1,true,true),
op!("hosts.stats","hosts.stats champ [champ motif …]","Répartition sur toutes les fiches filtrées, jusqu’à 100 groupes détaillés.","hosts.stats status",1,9,true,true),
op!("hosts.compare","hosts.compare nom_ou_uuid nom_ou_uuid","Compare deux fiches champ par champ.","hosts.compare P990001VA101001 P990001AM102002",2,2,true,true),
op!("hosts.duplicates","hosts.duplicates [uuid|name|fqdn]","Trouve les fiches qui partagent un UUID, un nom ou un DNS.","hosts.duplicates uuid",0,1,true,true),
op!("hosts.empty","hosts.empty champ [champ motif …]","Liste les fiches où un champ est vide.","hosts.empty contact site VA",1,9,true,true),
op!("hosts.silent","hosts.silent jours [champ motif …]","Liste les postes sans contact depuis plus de N jours, les plus anciens d’abord.","hosts.silent 30",1,9,true,true),
op!("fields.empty","fields.empty [champ motif …]","Compte les valeurs vides de chaque champ. Un champ absent de tout le relevé est inconnu.","fields.empty()",0,8,true,true),
op!("hosts.filter","hosts.filter champ motif …","Ouvre les fiches correspondantes dans Postes, toutes pages confondues, sans les cocher.",r#"let s = "VA"; hosts.filter("site",s);"#,2,8,false,true),
op!("sites.errors","sites.errors [champ motif …]","Compte par site les postes dont un paquet est en erreur ou à mettre à jour.","sites.errors()",0,8,true,true),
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
fn listed(s: &Spec) -> Value {
    json!({"command":s.name,"usage":s.usage,"summary":s.summary,"example":s.example})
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
    l: &Lecture,
    out: &mut Value,
) -> Result<String, String> {
    let hosts = l.hosts;
    if let Some(done) = parc::run(name, args, l, out) {
        return done;
    }
    if name == "hosts.show" {
        let h = parc::one(hosts, &args[0])?;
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
    out["total"] = json!(hosts.len());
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
        let shown = l.rows.max(100);
        out["totalGroups"] = json!(ordered.len());
        out["groups"] = json!(ordered
            .iter()
            .take(shown)
            .map(|(k, n)| json!({"value":k,"count":n}))
            .collect::<Vec<_>>());
        for (k, n) in ordered.iter().take(shown) {
            s += &format!("\n{n:>6}   {k}")
        }
        if ordered.len() > shown {
            s += &format!("\n{shown} groupes affichés sur {}.", ordered.len())
        }
    } else if name == "hosts.filter" {
        if count == 0 {
            return Err("Aucun résultat. La vue actuelle est conservée.".into());
        }
        out["kind"] = json!("filter");
        out["indices"] = json!(ids);
    } else if name == "hosts.find" {
        let mut rows = vec![];
        for i in ids.iter().take(l.rows) {
            let row = parc::row(&hosts[*i]);
            let [n, st, site] = ["name", "status", "site"].map(|k| string(&row[k]));
            s += &format!("\n{n:<16} {st:<12} {site}");
            rows.push(row);
        }
        s += &parc::cut(count, l);
        out["rows"] = json!(rows);
    }
    Ok(s)
}
/// Vagues seules, ou vagues et paquets d’une campagne. Le plan est celui de l’écran Lots.
fn preview(names: &[String], args: &[String], l: &Lecture, out: &mut Value) -> Result<String, String> {
    let n = |s: &str| s.parse::<u32>().map_err(|_| "Taille de lot incorrecte.");
    let ids = matched(l.hosts, &args[3..])?;
    if !names.is_empty() {
        crate::deploy::pairs(ids.len(), names.len())?;
    }
    let plan = crate::waves::prepare(
        &json!({"revision":l.revision,"indices":ids,"mode":args[2],"pilot":n(&args[0])?,"size":n(&args[1])?,"online":true}),
        l.hosts,
        l.revision,
    )?;
    let mut summary = vec![];
    let count = |v: &Value| v.as_array().map_or(0, Vec::len);
    let (excluded, offline) = (count(&plan["excluded"]), count(&plan["offline"]));
    let waves = plan["waves"].as_array().ok_or("Plan indisponible.")?;
    let (aside, spare) = (count(&plan["aside"]), count(&plan["spare"]));
    let kept = ids.len() - excluded - offline - aside - spare;
    let mut s = String::from("Simulation, aucun envoi");
    if !names.is_empty() {
        s += &format!(" · {} paquets · {} actions", names.len(), kept * names.len());
        out["packages"] = json!(names);
        out["actions"] = json!(kept * names.len());
    }
    s += &format!(" · {} vagues · {kept} retenus sur {} · {offline} hors ligne ou inconnus · {excluded} identités à vérifier",waves.len(),ids.len());
    if aside > 0 {
        s += &format!(" · {aside} mis de côté");
    }
    if spare > 0 {
        s += &format!(" · {spare} autres postes des mêmes sites");
    }
    for (i, w) in waves.iter().enumerate() {
        let title = string(&w["title"]);
        let size = count(&w["indices"]);
        let mut row = json!({"title":title,"size":size,"sites":w["sites"]});
        let mut line = format!("\n{title}    {size} postes · {} sites", w["sites"]);
        if !names.is_empty() {
            row["actions"] = json!(size * names.len());
            line += &format!(" · {} actions", size * names.len());
        }
        summary.push(row);
        if i < 30 {
            s += &line;
        }
    }
    if waves.len() > 30 {
        s += "\nAperçu des 30 premières vagues. Détail en JSON ou en CSV.";
    }
    out["waves"] = json!(summary);
    out["offline"] = json!(offline);
    out["excluded"] = json!(excluded);
    out["aside"] = json!(aside);
    out["spare"] = json!(spare);
    out["count"] = json!(ids.len());
    Ok(s)
}
/// Fichier maître et sites. Des nombres, jamais un nom de site ni une adresse.
pub(crate) fn config() -> Result<Value, String> {
    use crate::{master, studio::locations};
    if master::refused() {
        return Err(master::summary());
    }
    let sites = master::sites();
    let rows = sites
        .as_ref()
        .and_then(|v| v["places"].as_array())
        .map(Vec::as_slice)
        .unwrap_or_default();
    let preprod = rows.iter().filter(|v| locations::is_preprod(v)).count();
    let unlocated = rows
        .iter()
        .filter(|v| !locations::is_preprod(v) && (v["lat"].is_null() || v["lon"].is_null()))
        .count();
    let widgets = master::widget_source()
        .as_ref()
        .and_then(|v| v["widgets"].as_array())
        .map_or(0, Vec::len);
    let text = format!(
        "{} · Sites ({}) · Préproduction ({preprod}) · Sans coordonnées ({unlocated}) · Widgets ({widgets})",
        master::summary(),
        rows.len()
    );
    let facts = json!({"portable":master::portable_active(),"sites":rows.len(),"preprod":preprod,"unlocated":unlocated,"widgets":widgets});
    Ok(json!({"name":"config","kind":"text","facts":facts,"text":text}))
}
/// Champs que la page peut compléter. Une valeur propre à un poste ou à une personne n’est jamais proposée.
fn fields() -> Value {
    FIELDS
        .iter()
        .map(|(name, key)| match *name {
            "online" => json!({"name":name,"choices":["Joignable","Hors ligne"]}),
            _ => json!({"name":name,"key":key,"values":!SINGULAR.contains(name)}),
        })
        .collect()
}
#[cfg(test)]
fn run(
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
    read(line, &Lecture { hosts, revision, owner, cli, rows: PREVIEW }, off)
}
pub(crate) fn read(
    line: &str,
    l: &Lecture,
    off: &dyn Fn(&str) -> bool,
) -> Result<Value, String> {
    let Lecture { revision, owner, cli, .. } = *l;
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
            "campaign.plan" => &["campaign", "waves", "Lots"],
            "list.convert" => &["names"],
            "open" if c.args.len() > 1 => &["links"],
            _ => &[],
        };
        let place = if spec.name == "waves.plan" { 2 } else { 3 };
        let one = spec.name.ends_with(".plan") && c.args.get(place).is_some_and(|m| m == "one");
        if switches.iter().any(|id| off(id)) || one && off("wavePreview") {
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
 "help"=>{let s=SPECS.iter().find(|s|s.name.eq_ignore_ascii_case(arg)).ok_or("Aide inconnue. Utilisez commands.")?;o["rows"]=json!([listed(s)]);help(s)},
 "commands"=>{let needle=arg.to_lowercase();let found:Vec<_>=SPECS.iter().filter(|s|s.name.contains(&needle)||s.summary.to_lowercase().contains(&needle)).collect();o["rows"]=found.iter().map(|s|listed(s)).collect();found.iter().map(|s|format!("{:<15} {}{}",s.name,s.summary,if s.cli{""}else{" [GUI]"})).collect::<Vec<_>>().join("\n")},
 "version"=>format!("WAPTEXT {} · Rust · {}",env!("CARGO_PKG_VERSION"),if cli{"CLI"}else{"WebView2"}),
 "pages"=>{o["rows"]=TOOLS.iter().map(|p|json!({"page":p})).collect();TOOLS.join(" · ")},
 "commands.log" => {
    let events = crate::lectures::journal();
    let message = events.as_array().unwrap().iter().map(Value::to_string).collect::<Vec<_>>().join("\n");
    o["rows"] = events;
    if message.is_empty() { "Aucune lecture partagée pour cette session.".into() } else { message }
 },
 "inventory.count" | "inventory.summary" | "workspace.sections" => {
    let origin = if cli {crate::lectures::Origin::Cli} else {crate::lectures::Origin::Gui};
    let v = crate::lectures::invoke(spec.name,l.hosts,off,origin,revision,None)
        .ok_or("Lecture indisponible pour ce profil.")?;
    let message = match spec.name {
        "inventory.count" => format!("Postes · {v}"),
        "inventory.summary" => format!("Total {} · OK {} · À mettre à jour {} · En erreur {} · Autres {}",
            v["total"], v["ok"], v["upgrade"], v["error"], v["other"]),
        _ => {
            let sections = v.as_array().ok_or("Liste indisponible.")?;
            o["rows"] = sections.iter().map(|id| json!({"page":id})).collect();
            sections.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" · ")
        }
    };
    o["value"] = v;
    message
 },
 "fields"=>{o["rows"]=FIELDS.iter().map(|p|json!({"field":p.0})).collect();format!("Paires champ + motif, cumulées avec ET. Utilisez * pour plusieurs caractères, ? pour un. Entre guillemets, une chaîne vide recherche les valeurs manquantes.\n{}",FIELDS.iter().map(|p|p.0).collect::<Vec<_>>().join(" · "))},
 "clear"=>{o["kind"]=json!("clear");String::new()},
 "whoami"=>owner.map(|x|format!("WAPT · {}",clean(string(&x["user"])))).unwrap_or_else(||"Aucune session WAPT.".into()),
 "open"=>{let link=lien::target(&args.iter().map(String::as_str).collect::<Vec<_>>())?;if let lien::Link::Page(page)=link{o["kind"]=json!("open");o["page"]=json!(page)}else{o["kind"]=json!("link");o["link"]=json!(link.to_string())}format!("Ouvrir {link}")},
 "report"=>{if arg.is_empty()||arg.len()>9||arg.starts_with('0')||!arg.bytes().all(|c|c.is_ascii_digit()){return Err("Numéro de rapport attendu, de 1 à 999999999.".into())}o["kind"]=json!("report");o["arg"]=json!(arg);format!("Rapport {arg} à vérifier avant exécution.")},
 "list.convert"=>{let data=crate::liste::convert(&json!({"text":arg.replace(' ',"\n"),"dedupe":true,"detect":true}))?;let s=format!("{}\n{} noms · {} doublons · {} rejets", string(&data["value"]),data["count"],data["duplicates"],data["invalid"]);o["rows"]=string(&data["value"]).split('|').filter(|n|!n.is_empty()).map(|n|json!({"name":n})).collect();o["list"]=data;s},
 "config"=>{o=config()?;string(&o["text"]).to_owned()},
 "waves.plan"=>preview(&[],args,l,&mut o)?,
 "campaign.plan"=>{
  let names:Vec<_>=arg.split([' ',',']).filter(|s|!s.is_empty()).collect();
  preview(&crate::deploy::basket(&names)?,&args[1..],l,&mut o)?
 },
 _ if spec.data=>host_op(spec.name,args,l,&mut o)?,
 _=>return Err("Commande non disponible.".into())
 };
        o["text"] = json!(text);
        bytes += o.to_string().len();
        // La page reçoit un aperçu. Un script peut demander la liste entière.
        if bytes > if cli { 64 } else { 1 } * 1024 * 1024 {
            return Err("Résultat trop volumineux. Réduisez le nombre de commandes.".into());
        }
        outputs.push(o);
    }
    let commands=SPECS.iter().map(|s|json!({"name":s.name,"usage":s.usage,"summary":s.summary,"example":s.example,"cli":s.cli})).collect::<Vec<_>>();
    Ok(json!({"commands":commands,"fields":fields(),"outputs":outputs,"revision":revision}))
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

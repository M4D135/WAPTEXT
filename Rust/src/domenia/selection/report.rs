//! Présentation locale limitée aux effectifs du résultat affiché.
//! Le constructeur de diapositives ne reçoit ni les lignes ni la requête.
use super::*;

pub(in crate::domenia) const ALERTS: [&str; 6] = [
    "Verrouillés",
    "Désactivés",
    "Comptes expirés",
    "Mots de passe expirés",
    "Échéance sous 14 jours",
    "Changement obligatoire",
];

pub(in crate::domenia) fn alert_flags(row: &Value) -> [bool; 6] {
    let user = row["kind"] == "user";
    [
        user && row["locked"] == true,
        matches!(field(row, "kind"), "user" | "computer") && row["enabled"] == false,
        user && row["accountExpiry"] == "expired",
        user && (row["pwdExpired"] == true || row["pwdExpiry"] == "expired"),
        user && (row["accountExpiry"] == "soon" || row["pwdExpiry"] == "soon"),
        user && row["mustChange"] == true,
    ]
}

impl State {
    // L’archive a déjà retenu la dernière occurrence de chaque GUID.
    // Ne jamais réintroduire une ancienne alerte résolue via le filtre.
    pub(in crate::domenia) fn archived_alerts(
        &self,
        out: &mut String,
        rows: &mut Vec<(usize, usize)>,
    ) {
        let mut totals = [0usize; 6];
        let mut affected = 0;
        let wanted = self.archive.column.as_str();
        let choice = wanted.parse::<usize>().ok().filter(|n| *n < ALERTS.len());
        rows.retain(|&(i, j)| {
            let flags = alert_flags(&self.history[i].rows[j]);
            let any = flags.contains(&true);
            affected += usize::from(any);
            for (count, flag) in totals.iter_mut().zip(flags) {
                *count += usize::from(flag);
            }
            if wanted == "any" {
                any
            } else {
                choice.is_none_or(|n| flags[n])
            }
        });
        let selected = |on| if on { " selected" } else { "" };
        let _ = write!(
            out,
            r#"<label class="field ad-summary"><span>Alertes des derniers relevés</span><select name="column">
            <option value="">Tous les objets</option><option value="any"{}>Au moins une alerte · {affected}</option>"#,
            selected(wanted == "any")
        );
        for (i, (label, count)) in ALERTS.into_iter().zip(totals).enumerate() {
            let _ = write!(
                out,
                r#"<option value="{i}"{}>{label} · {count}</option>"#,
                selected(choice == Some(i))
            );
        }
        out.push_str("</select></label>");
    }
}

fn counts(list: &Reading, rows: &[(usize, Link)]) -> [usize; 6] {
    let mut totals = [0; 6];
    for (i, _) in rows {
        for (total, present) in totals.iter_mut().zip(alert_flags(&list.rows[*i])) {
            *total += usize::from(present);
        }
    }
    totals
}

pub(in crate::domenia) fn summary(out: &mut String, list: &Reading, rows: &[(usize, Link)]) {
    if rows.is_empty() {
        return;
    }
    let alerts = counts(list, rows);
    if alerts.iter().any(|&n| n > 0) {
        out.push_str(r#"<div class="ad-summary actions"><small>Sur les résultats filtrés</small>"#);
        for (n, label) in alerts.into_iter().zip(ALERTS) {
            if n > 0 {
                let _ = write!(out, r#"<span class="tag">{label} · {n}</span>"#);
            }
        }
        out.push_str("</div>");
    }
    let _ = write!(
        out,
        r#"<details class="ad-report"><summary>Bilan de supervision AD · {} objets</summary>
        <small>Deux diapositives sur les résultats filtrés, toutes pages confondues. Uniquement des effectifs, sans identité ni chemin. Vérifiez les petits effectifs avant tout partage.</small>
        <form class="actions"><label class="field"><span>Présentation locale</span><select name="format">
        <option value="html">HTML autonome</option><option value="pdf">PDF</option><option value="pptx">PowerPoint</option></select></label>
        <button type="submit" class="soft" data-op="adReport">Exporter le bilan AD</button></form></details>"#,
        rows.len()
    );
}

#[derive(Default)]
struct Totals {
    objects: [usize; 3],
    state: [usize; 3],
    lock: [usize; 3],
    activity: [usize; 4],
    account: [usize; 5],
    password: [usize; 5],
    alerts: [usize; 6],
    partial: bool,
    past: bool,
    subset: bool,
}

fn expiry(state: &str) -> usize {
    match state {
        "expired" => 0,
        "soon" => 1,
        "future" => 2,
        "never" => 3,
        _ => 4,
    }
}

fn lines<const N: usize>(labels: [&'static str; N], counts: [usize; N]) -> Vec<Value> {
    labels
        .into_iter()
        .zip(counts)
        .map(|(label, value)| json!({"label":label,"value":value}))
        .collect()
}

impl Totals {
    fn collect(list: &Reading, rows: &[(usize, Link)], subset: bool) -> Self {
        let mut totals = Self {
            alerts: counts(list, rows),
            partial: !list.warning.is_empty(),
            past: list.past,
            subset,
            ..Default::default()
        };
        let bucket = |flag: &Value| match flag.as_bool() {
            Some(true) => 0,
            Some(false) => 1,
            None => 2,
        };
        for (i, _) in rows {
            let row = &list.rows[*i];
            match field(row, "kind") {
                "user" => {
                    totals.objects[0] += 1;
                    totals.lock[bucket(&row["locked"])] += 1;
                    totals.account[expiry(field(row, "accountExpiry"))] += 1;
                    let pwd = if row["pwdExpired"] == true {
                        0
                    } else if row["pwdNever"] == true {
                        3
                    } else {
                        expiry(field(row, "pwdExpiry"))
                    };
                    totals.password[pwd] += 1;
                }
                "computer" => totals.objects[1] += 1,
                "group" => {
                    totals.objects[2] += 1;
                    continue;
                }
                _ => continue,
            }
            totals.state[bucket(&row["enabled"])] += 1;
            let age = match row["lastLogonDays"].as_u64() {
                Some(0..=29) => 0,
                Some(30..=89) => 1,
                Some(_) => 2,
                None => 3,
            };
            totals.activity[age] += 1;
        }
        totals
    }

    fn deck(&self) -> Value {
        let source = format!(
            "{} · {}{}",
            if self.past {
                "Historique"
            } else {
                "Relevé AD"
            },
            if self.subset {
                "Sélection filtrée"
            } else {
                "Résultats filtrés"
            },
            if self.partial {
                " · Lecture partielle"
            } else {
                ""
            }
        );
        let overview = "Objets et activité";
        let warnings = "Alertes et échéances";
        let dates = [
            "Expiré",
            "Sous 14 jours",
            "Plus tard",
            "Sans échéance",
            "Inconnu",
        ];
        let users = self.objects[0];
        let accounts = users + self.objects[1];
        json!({
            "title":"Supervision Active Directory", "source":source,
            "date":format!("Export du {}",stamp()),
            "context":"Toutes les pages du filtre. Les alertes peuvent se cumuler. Les valeurs inconnues restent distinctes.",
            "widgets":[
                {"id":1,"section":overview,"title":"Objets visibles","caption":"Répartition par type d’objet","type":"ring",
                 "value":accounts+self.objects[2],"color":"#315AB8","rows":lines(["Utilisateurs","Ordinateurs","Groupes"],self.objects)},
                {"id":2,"section":overview,"title":"État des comptes","caption":"Utilisateurs et ordinateurs","type":"bar",
                 "value":accounts,"color":"#087C81","rows":lines(["Activés","Désactivés","Inconnu"],self.state)},
                {"id":3,"section":overview,"title":"Dernière connexion AD estimée","caption":"Utilisateurs et ordinateurs · date répliquée","type":"bar",
                 "value":accounts,"color":"#4862B9","rows":lines(["Moins de 30 jours","30 à 89 jours","90 jours ou plus","Date inconnue"],self.activity)},
                {"id":4,"section":overview,"title":"Verrouillage des utilisateurs","caption":"Comptes utilisateurs uniquement","type":"table",
                 "value":users,"color":"#7255AA","rows":lines(["Verrouillés","Non verrouillés","Inconnu"],self.lock)},
                {"id":5,"section":warnings,"title":"Alertes du relevé","caption":"Les désactivations comprennent aussi les comptes d’ordinateurs.","type":"bar",
                 "color":"#B64C50","rows":lines(ALERTS,self.alerts)},
                {"id":6,"section":warnings,"title":"Expiration du compte","caption":"Comptes utilisateurs uniquement","type":"bar",
                 "value":users,"color":"#CA6B26","rows":lines(dates,self.account)},
                {"id":7,"section":warnings,"title":"Expiration du mot de passe","caption":"Comptes utilisateurs uniquement","type":"bar",
                 "value":users,"color":"#7353AC","rows":lines(dates,self.password)}
            ],
            "slides":[
                {"title":overview,"items":[
                    {"id":1,"x":0,"y":0,"w":49,"h":49},{"id":2,"x":51,"y":0,"w":49,"h":49},
                    {"id":3,"x":0,"y":51,"w":49,"h":49},{"id":4,"x":51,"y":51,"w":49,"h":49}
                ]},
                {"title":warnings,"items":[
                    {"id":5,"x":0,"y":0,"w":51,"h":100},{"id":6,"x":53,"y":0,"w":47,"h":49},
                    {"id":7,"x":53,"y":51,"w":47,"h":49}
                ]}
            ]
        })
    }
}

impl State {
    fn report_data<'a>(&self, input: &'a Value, index: &Index) -> Result<(&'a str, Value), String> {
        if self.tab != "search"
            || self.selection.in_series()
            || input["op"] != "adReport"
            || !input
                .as_object()
                .is_some_and(|o| o.keys().all(|k| matches!(k.as_str(), "op" | "format")))
        {
            return Err(STALE.into());
        }
        let format = match input.get("format") {
            None => "html",
            Some(v) => v
                .as_str()
                .filter(|s| matches!(*s, "html" | "pdf" | "pptx"))
                .ok_or(INVALID)?,
        };
        let list = self.current().ok_or(STALE)?;
        let rows = self.selection.visible(list, index);
        if rows.is_empty() {
            return Err("Aucun résultat visible à présenter.".into());
        }
        Ok((
            format,
            Totals::collect(list, &rows, self.selection.only()).deck(),
        ))
    }

    pub(in crate::domenia) fn export_report(&self, input: &Value, index: &Index) -> Data {
        let (format, deck) = self.report_data(input, index)?;
        #[cfg(any(windows, test))]
        {
            let bytes = crate::presentation_export::build(format, &deck)?;
            let receipt = crate::desktop::export_config(format, &bytes)?;
            Ok(json!({"exportReceipt":receipt}))
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (format, deck);
            Err("Export disponible sous Windows.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> State {
        let mut state = State::default();
        let mut rows: Vec<_> = (0..SIZE + 2)
            .map(|i| {
                json!({
                    "kind":"user","id":format!("aaaaaaaa-1111-4333-8444-{i:012}"),
                    "dn":format!("CN=Personne-{i},OU=Zone-Exemple,DC=example,DC=invalid"),
                    "name":format!("Personne-{i:03}"),"account":format!("CompteExemple-{i}"),
                    "display":"LibelléExemple","locked":i%2==0,"enabled":i!=0,
                    "accountExpiry":if i==0 {"expired"} else {"unknown"},
                    "pwdExpiry":if i==1 {"soon"}else{"never"},
                    "mustChange":i==3
                })
            })
            .collect();
        rows[1]["enabled"] = Value::Null;
        rows[2]["pwdExpired"] = json!(true);
        for (row, age) in rows.iter_mut().zip([29, 30, 89, 90]) {
            row["lastLogonDays"] = json!(age);
        }
        rows.push(
            json!({"kind":"computer","id":"bbbbbbbb-1111-4333-8444-000000000001",
            "dn":"CN=PC-Exemple,DC=example,DC=invalid","name":"PC-Exemple","enabled":false,
            "dns":"pc-exemple.example.invalid"}),
        );
        rows.push(
            json!({"kind":"group","id":"cccccccc-1111-4333-8444-000000000002",
            "dn":"CN=GroupeExemple,DC=example,DC=invalid","name":"GroupeExemple","locked":true}),
        );
        state
            .run(&json!({"op":"list","kind":"all"}), &[], &[], &mut |_| {
                Ok(json!({"op":"list","rows":rows,"warning":"MessageExemple"}))
            })
            .unwrap();
        state
    }

    fn local(state: &mut State, input: Value) -> Value {
        state
            .run(&input, &[], &[], &mut |_| {
                panic!("Aucune consultation attendue")
            })
            .unwrap()
    }

    #[test]
    fn report_reuses_all_filtered_rows_and_excludes_all_directory_text() {
        let mut state = fixture();
        let index = Index::new(&[]);
        let input = json!({"op":"adReport"});
        let (_, all) = state.report_data(&input, &index).unwrap();
        assert_eq!(all["widgets"][0]["value"], SIZE + 4);
        assert_eq!(all["widgets"][1]["value"], SIZE + 3);
        assert_eq!(all["widgets"][4]["rows"][1]["value"], 2);
        let visible = local(
            &mut state,
            json!({"op":"filter","filter":"Personne-","facet":"user"}),
        );
        assert!(field(&visible, "html").contains("Verrouillés · 21"));
        local(&mut state, json!({"op":"page","key":"1"}));
        let (format, deck) = state.report_data(&input, &index).unwrap();
        assert_eq!(format, "html");
        assert_eq!(deck["widgets"][0]["value"], SIZE + 2);
        assert_eq!(deck["widgets"][1]["rows"][2]["value"], 1);
        assert_eq!(
            deck["widgets"][2]["rows"],
            json!(lines(
                [
                    "Moins de 30 jours",
                    "30 à 89 jours",
                    "90 jours ou plus",
                    "Date inconnue"
                ],
                [1, 2, 1, SIZE - 2]
            ))
        );
        assert_eq!(
            deck["widgets"][4]["rows"],
            json!(lines(ALERTS, [21, 1, 1, 1, 1, 1]))
        );
        assert!(field(&deck, "source").contains("Lecture partielle"));
        let html =
            String::from_utf8(crate::presentation_export::build(format, &deck).unwrap()).unwrap();
        assert_eq!(html.matches("<figure ").count(), 2);
        assert!(html.contains("default-src 'none'") && !html.contains("<script"));
        for marker in [
            "Personne-",
            "CompteExemple",
            "LibelléExemple",
            "Zone-Exemple",
            "example.invalid",
            "GroupeExemple",
            "aaaaaaaa-1111",
            "MessageExemple",
            "DC=example",
            "PC-Exemple",
        ] {
            assert!(
                !deck.to_string().contains(marker)
                    && !all.to_string().contains(marker)
                    && !html.contains(marker)
            );
        }
        assert!(crate::presentation_export::build("pdf", &deck)
            .unwrap()
            .starts_with(b"%PDF-"));
        assert!(crate::presentation_export::build("pptx", &deck)
            .unwrap()
            .starts_with(b"PK"));
    }

    #[test]
    fn only_a_nonempty_visible_subset_and_known_format_are_accepted() {
        let mut state = fixture();
        let index = Index::new(&[]);
        let input = json!({"op":"adReport","format":"pdf"});
        local(&mut state, json!({"op":"filter","facet":"user"}));
        local(&mut state, json!({"op":"adPick","key":"0"}));
        local(&mut state, json!({"op":"adOnly"}));
        let (format, deck) = state.report_data(&input, &index).unwrap();
        assert_eq!(format, "pdf");
        assert_eq!(deck["widgets"][0]["value"], 1);
        assert!(field(&deck, "source").contains("Sélection filtrée"));
        for other in [
            json!({"op":"adReport","format":"json"}),
            json!({"op":"adReport","format":null}),
            json!({"op":"adReport","path":"fichier"}),
            json!({"op":"adReport","report":"à ignorer"}),
        ] {
            assert!(state.report_data(&other, &index).is_err());
        }
        local(&mut state, json!({"op":"filter","filter":"absent"}));
        assert!(state.report_data(&input, &index).is_err());
        local(&mut state, json!({"op":"filter"}));
        local(&mut state, json!({"op":"history"}));
        assert!(state.report_data(&input, &index).is_err());
    }
}

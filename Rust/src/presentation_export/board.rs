//! Un tableau de Supervision entier, sans diapo. Une valeur absente reste vide, jamais zéro.
use super::*;

pub(super) fn validate(data: &Value) -> Result<Deck<'_>> {
    let (mut deck, palette) = frame(data)?;
    for v in data["widgets"].as_array().filter(|a| (1..=40).contains(&a.len())).ok_or(BAD)? {
        deck.widgets.push(widget(v, &palette)?);
    }
    if deck.widgets.iter().map(|w| w.rows.len()).sum::<usize>() > 100_000 {
        return Err(LARGE.into());
    }
    Ok(deck)
}
/// Date, source et périmètre du widget, sinon ceux du tableau.
fn origin<'a>(d: &Deck<'a>, w: &Widget<'a>) -> [&'a str; 3] {
    let board = [d.date, d.source, d.context];
    std::array::from_fn(|i| if w.from[i].is_empty() { board[i] } else { w.from[i] })
}
pub(super) fn csv(d: &Deck) -> Result<String> {
    let mut out = format!(
        "\u{feff}{}\r\nSection;Indicateur;Forme;Libellé;Valeur;Total;Précision;Date;Source;Périmètre\r\n",
        protected(&format!("{} · {} · {} · {}", d.title, d.date, d.source, d.context))
    );
    let num = |n: f64| n.to_string().replace('.', ",");
    for w in &d.widgets {
        let head = [w.section, w.title, kind(w.kind)].map(protected).join(";");
        let tail = format!("{};{}", protected(w.caption), origin(d, w).map(protected).join(";"));
        let total = w.value.map(num).unwrap_or_else(|| shown(w, ""));
        if w.kind == "number" || w.rows.is_empty() {
            let _ = write!(out, "{head};;{total};;{tail}\r\n");
            continue;
        }
        for (i, (label, n)) in w.rows.iter().enumerate() {
            let total = if i == 0 { total.as_str() } else { "" };
            let _ = write!(out, "{head};{};{};{total};{tail}\r\n", protected(label), num(*n));
            if out.len() > LIMIT {
                return Err(LARGE.into());
            }
        }
    }
    Ok(out)
}
pub(super) fn html(d: &Deck) -> Result<String> {
    let mut out = format!(
        r#"<!doctype html><html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'"><title>{0}</title><style>*{{box-sizing:border-box}}body{{margin:0 auto;padding:26px;background:#e8eef5;color:#112541;font:15px/1.45 'Segoe UI',Arial,sans-serif;max-width:1440px;overflow-wrap:anywhere}}header{{background:#112541;color:#fff;border-radius:10px;padding:18px 24px}}h1{{font-size:26px;margin:0}}header p{{margin:4px 0;color:#dceaf8}}h2{{font-size:19px;margin:26px 0 10px}}.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(420px,100%),1fr));gap:16px;align-items:start}}figure{{margin:0;background:#fff;border-radius:8px;padding:10px;break-inside:avoid}}svg{{display:block;width:100%;height:auto;font-family:Arial,sans-serif}}figcaption,small{{color:#465d78}}table{{width:100%;border-collapse:collapse;margin-top:8px;font-size:13px}}td,th{{text-align:left;padding:.3em .6em}}tr:nth-child(even){{background:#f2f6fb}}th{{background:#112541;color:#fff}}td:last-child,th:last-child{{text-align:right;font-variant-numeric:tabular-nums}}@media print{{body{{background:#fff;padding:0;print-color-adjust:exact}}}}</style></head><body><header><h1>{0}</h1><p>{1} · {2}</p><p>{3}</p>"#,
        xml(d.title), xml(d.date), xml(d.source), xml(d.context)
    );
    if !d.warning.is_empty() {
        let _ = write!(out, "<p><b>{}</b></p>", xml(d.warning));
    }
    out.push_str("</header>");
    let mut done: Vec<&str> = Vec::new();
    for w in &d.widgets {
        if done.contains(&w.section) {
            continue;
        }
        done.push(w.section);
        let _ = write!(out, r#"<h2>{}</h2><div class="grid">"#, xml(if w.section.is_empty() { "Indicateurs" } else { w.section }));
        for w in d.widgets.iter().filter(|o| o.section == w.section) {
            let high = if w.kind == "number" || w.visible.is_empty() { 170. } else { 300. };
            let mut scene = Scene::default();
            scene.widget(w, Rect(0., 0., 560., high), None);
            let _ = write!(out, r#"<figure><svg role="img" aria-label="{}" viewBox="0 0 560 {high}">"#, xml(w.title));
            svg(&mut out, scene.0);
            let [date, source, scope] = origin(d, w);
            let _ = write!(
                out,
                "</svg><figcaption>{}<br><small>{} · {} · {}</small></figcaption>",
                xml(w.caption), xml(date), xml(source), xml(scope)
            );
            if w.kind != "number" && !w.rows.is_empty() {
                out.push_str("<table><thead><tr><th>Libellé</th><th>Valeur</th></tr></thead><tbody>");
                for (label, n) in &w.rows {
                    let _ = write!(out, "<tr><td>{}</td><td>{}</td></tr>", xml(label), fr(*n));
                    if out.len() > LIMIT {
                        return Err(LARGE.into());
                    }
                }
                out.push_str("</tbody></table>");
            }
            out.push_str("</figure>");
        }
        out.push_str("</div>");
    }
    out.push_str("</body></html>");
    Ok(out)
}

//! Présentation d’un relevé déjà calculé. Aucun accès au réseau ou au disque.
//! Les trois rendus de pages partagent les mêmes primitives, textes et placements.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

mod blocks;
mod board;
mod charts;

type Result<T> = std::result::Result<T, String>;
const BAD: &str = "Présentation invalide. Vérifiez les pages, les widgets et leurs dimensions.";
const LARGE: &str = "Présentation trop volumineuse. Réduisez le nombre de widgets ou de lignes.";
const LIMIT: usize = 48 * 1024 * 1024;
const XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

// Teinte et contour d’une catégorie, choisis par la page. Les points vont de 0 à 100.
#[derive(Clone)]
struct Mark<'a> {
    color: &'a str,
    points: Vec<(f64, f64)>,
}
struct Widget<'a> {
    title: &'a str,
    section: &'a str,
    kind: &'a str,
    color: &'a str,
    value: Option<f64>,
    caption: &'a str,
    rows: Vec<(&'a str, f64)>,
    visible: Vec<(String, f64)>,
    marks: Vec<Mark<'a>>, // Une par ligne visible, ou aucune en palette standard.
    masked: bool, // Effectif trop petit pour sortir. Une absence reste « N/D ».
    from: [&'a str; 3], // Date, source et périmètre propres au widget, vides sinon.
    hidden: usize, // Lignes absentes de l’extrait, hors ligne « Autres ».
    pages: Vec<usize>,
}
enum Item<'a> {
    Widget(usize),
    Text(blocks::Text<'a>),
    Map,
}
struct Slide<'a> {
    title: &'a str,
    notes: &'a str,
    items: Vec<(Item<'a>, [f64; 4])>,
}
struct Deck<'a> {
    title: &'a str,
    source: &'a str,
    date: &'a str,
    context: &'a str,
    widgets: Vec<Widget<'a>>,
    slides: Vec<Slide<'a>>,
    map: Option<blocks::Map<'a>>,
    warning: &'a str, // Réserves acceptées, rappelées sur la première page.
    sections: bool,   // Excel : une feuille de plus par section.
    charts: bool,     // PowerPoint : graphiques modifiables.
}
fn text(v: &Value, max: usize) -> Result<&str> {
    v.as_str()
        .filter(|s| {
            s.chars().count() <= max
                && !s.chars().any(|c| {
                    matches!(c, '\u{fffe}' | '\u{ffff}')
                        || (c.is_control() && !matches!(c, '\t' | '\n' | '\r'))
                })
        })
        .ok_or_else(|| BAD.into())
}
fn title(v: &Value, max: usize) -> Result<&str> {
    let s = text(v, max)?;
    if s.trim().is_empty() {
        return Err(BAD.into());
    }
    Ok(s)
}
fn number(v: &Value) -> Result<f64> {
    v.as_f64()
        .filter(|n| n.is_finite() && n.abs() <= 9_007_199_254_740_991.)
        .ok_or_else(|| BAD.into())
}
fn id(v: &Value) -> Result<String> {
    if let Some(n) = v.as_u64() {
        return Ok(n.to_string());
    }
    Ok(title(v, 128)?.to_owned())
}
fn hue(v: &Value) -> Result<&str> {
    text(v, 7)?
        .strip_prefix('#')
        .filter(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| BAD.into())
}
fn mark(v: &Value) -> Result<Mark<'_>> {
    let mut points = Vec::new();
    for p in v["points"]
        .as_array()
        .filter(|a| (3..=64).contains(&a.len()))
        .ok_or(BAD)?
    {
        let p = (number(&p[0])?, number(&p[1])?);
        if !(0.0..=100.0).contains(&p.0) || !(0.0..=100.0).contains(&p.1) {
            return Err(BAD.into());
        }
        points.push(p);
    }
    Ok(Mark {
        color: hue(&v["color"])?,
        points,
    })
}
// Limite de lecture du graphique uniquement. Les données détaillées restent complètes.
fn visible(rows: &[(&str, f64)], kind: &str, limit: usize, raw: bool) -> Vec<(String, f64)> {
    let count = limit.min(rows.len());
    let skip = if kind == "line" {
        rows.len() - count
    } else {
        0
    };
    let mut result = rows[skip..skip + count]
        .iter()
        .map(|(s, v)| (s.to_string(), *v))
        .collect::<Vec<_>>();
    if !raw && count < rows.len() && matches!(kind, "ring" | "bar" | "column") {
        result.push((
            format!("Autres ({})", rows.len() - count),
            rows[count..].iter().map(|r| r.1).sum(),
        ));
    }
    result
}
fn widget<'a>(v: &'a Value, palette: &[Mark<'a>]) -> Result<Widget<'a>> {
    let kind = text(&v["type"], 10)?;
    let color = hue(&v["color"])?;
    if !matches!(
        kind,
        "number" | "bar" | "column" | "ring" | "line" | "table"
    ) {
        return Err(BAD.into());
    }
    let mut rows = Vec::new();
    for row in v["rows"].as_array().ok_or(BAD)? {
        rows.push((text(&row["label"], 4096)?, number(&row["value"])?));
    }
    let limit = match v.get("limit") {
        Some(n) => n.as_u64().filter(|n| (1..=20).contains(n)).ok_or(BAD)? as usize,
        None => 6,
    };
    let raw = flag(v, "raw")?;
    let shown = visible(&rows, kind, limit, raw);
    // La ligne « Autres » dépasse la limite et annonce déjà le reste.
    let hidden = if shown.len() > limit {
        0
    } else {
        rows.len() - shown.len()
    };
    let mut marks = Vec::new();
    if let Some(list) = v.get("marks") {
        for n in list.as_array().ok_or(BAD)? {
            let n = n.as_u64().and_then(|n| palette.get(n as usize));
            marks.push(n.ok_or(BAD)?.clone());
        }
        // Une marque de moins donnerait à une catégorie la forme d’une autre.
        if marks.len() != shown.len() {
            return Err(BAD.into());
        }
    }
    let mut from = [""; 3];
    for (slot, key) in from.iter_mut().zip(["date", "source", "scope"]) {
        if let Some(v) = v["from"].get(key) {
            *slot = text(v, 512)?;
        }
    }
    let masked = flag(v, "masked")?;
    if masked && !v["value"].is_null() {
        return Err(BAD.into());
    }
    Ok(Widget {
        visible: shown,
        masked,
        from,
        marks,
        hidden,
        title: title(&v["title"], 256)?,
        section: text(&v["section"], 256)?,
        caption: text(&v["caption"], 1024)?,
        value: if v["value"].is_null() {
            None
        } else {
            Some(number(&v["value"])?)
        },
        kind,
        color,
        rows,
        pages: Vec::new(),
    })
}
fn flag(v: &Value, key: &str) -> Result<bool> {
    v.get(key).map_or(Ok(false), |v| v.as_bool().ok_or_else(|| BAD.into()))
}
fn frame(data: &Value) -> Result<(Deck<'_>, Vec<Mark<'_>>)> {
    let deck = Deck {
        title: title(&data["title"], 80)?,
        source: text(&data["source"], 512)?,
        date: text(&data["date"], 96)?,
        context: text(&data["context"], 12000)?,
        slides: Vec::new(),
        widgets: Vec::new(),
        map: data.get("map").map(blocks::map).transpose()?,
        warning: data.get("warning").map_or(Ok(""), |v| text(v, 400))?,
        sections: flag(data, "sections")?,
        charts: flag(data, "charts")?,
    };
    let mut palette = Vec::new();
    if let Some(list) = data.get("palette") {
        for v in list.as_array().filter(|a| a.len() <= 32).ok_or(BAD)? {
            palette.push(mark(v)?);
        }
    }
    Ok((deck, palette))
}
fn validate(data: &Value) -> Result<Deck<'_>> {
    let (mut deck, palette) = frame(data)?;
    let mut all = BTreeMap::new();
    for v in data["widgets"]
        .as_array()
        .filter(|a| a.len() <= 1024)
        .ok_or(BAD)?
    {
        if all.insert(id(&v["id"])?, v).is_some() {
            return Err(BAD.into());
        }
    }
    let mut selected = BTreeMap::new();
    let mut count = 0;
    let mut nrows = 0;
    for page in data["slides"]
        .as_array()
        .filter(|a| (1..=40).contains(&a.len()))
        .ok_or(BAD)?
    {
        let mut slide = Slide {
            title: title(&page["title"], 80)?,
            notes: page.get("notes").map_or(Ok(""), |v| text(v, 2000))?,
            items: Vec::new(),
        };
        let mut seen = BTreeSet::new();
        for item in page["items"]
            .as_array()
            .filter(|a| a.len() <= 20)
            .ok_or(BAD)?
        {
            count += 1;
            if count > 300 {
                return Err(LARGE.into());
            }
            let content = match item.get("kind") {
                Some(kind) => match text(kind, 8)? {
                    "text" => Item::Text(blocks::text_block(item)?),
                    "map" if deck.map.is_some() => Item::Map,
                    _ => return Err(BAD.into()),
                },
                None => {
                    let key = id(&item["id"])?;
                    let index = match selected.get(&key) {
                        Some(&i) => i,
                        None => {
                            let w = widget(all.get(&key).ok_or(BAD)?, &palette)?;
                            nrows += w.rows.len();
                            if nrows > 100_000 {
                                return Err(LARGE.into());
                            }
                            let i = deck.widgets.len();
                            deck.widgets.push(w);
                            selected.insert(key, i);
                            i
                        }
                    };
                    if !seen.insert(index) {
                        return Err(BAD.into());
                    }
                    deck.widgets[index].pages.push(deck.slides.len() + 1);
                    Item::Widget(index)
                }
            };
            let mut coords = [0.; 4];
            for (i, k) in ["x", "y", "w", "h"].into_iter().enumerate() {
                let n = number(&item[k])? * 10.;
                if !(0.0..=1000.0).contains(&n) || (n - n.round()).abs() > 0.000001 {
                    return Err(BAD.into());
                }
                coords[i] = n.round();
            }
            let [x, y, w, h] = coords;
            if w < 50. || h < 50. || x + w > 1000. || y + h > 1000. {
                return Err(BAD.into());
            }
            slide.items.push((content, coords));
        }
        deck.slides.push(slide);
    }
    Ok(deck)
}
pub(crate) fn build(format: &str, data: &Value) -> Result<Vec<u8>> {
    if matches!(format, "boardCsv" | "boardHtml") {
        let deck = board::validate(data)?;
        let out = if format == "boardCsv" { board::csv(&deck)? } else { board::html(&deck)? };
        return if out.len() > LIMIT { Err(LARGE.into()) } else { Ok(out.into_bytes()) };
    }
    let deck = validate(data)?;
    let bytes = match format {
        "html" => html(&deck)?.into_bytes(),
        "csv" => csv(&deck)?.into_bytes(),
        "xlsx" => xlsx(&deck)?,
        "pptx" => pptx(&deck)?,
        "pdf" => pdf(&deck)?,
        _ => return Err("Format de présentation inconnu.".into()),
    };
    if bytes.len() > LIMIT {
        return Err(LARGE.into());
    }
    Ok(bytes)
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
fn kind(s: &str) -> &'static str {
    match s {
        "number" => "Chiffre clé",
        "bar" => "Barres",
        "column" => "Colonnes",
        "line" => "Courbe",
        "ring" => "Anneau",
        _ => "Tableau",
    }
}
fn fr(n: f64) -> String {
    let raw = n.abs().to_string();
    let (a, b) = raw.split_once('.').unwrap_or((&raw, ""));
    let mut s = if n < 0. {
        "-".to_owned()
    } else {
        String::new()
    };
    for (i, c) in a.chars().enumerate() {
        if i > 0 && (a.len() - i) % 3 == 0 {
            s.push(' ')
        }
        s.push(c);
    }
    if !b.is_empty() {
        s.push(',');
        s.push_str(b);
    }
    s
}
fn shown(w: &Widget, absent: &str) -> String {
    match w.value {
        Some(n) => fr(n),
        None if w.masked => "< 5".into(),
        None => absent.into(),
    }
}
fn pages(w: &Widget) -> String {
    w.pages
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
fn protected(s: &str) -> String {
    let quote = s
        .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '\u{feff}' | '\u{200b}'))
        .starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
        || s.starts_with(['\t', '\n', '\r']);
    format!(
        "\"{}{}\"",
        if quote { "'" } else { "" },
        s.replace('"', "\"\"")
    )
}
const HEADERS: [&str; 9] = [
    "Diapos",
    "Rubrique",
    "Indicateur",
    "Type",
    "Total",
    "Précision",
    "Libellé",
    "Valeur",
    "Date",
];
fn csv(deck: &Deck) -> Result<String> {
    let mut out = format!(
        "\u{feff}{};Présentation;Source;Contexte\r\n",
        HEADERS.join(";")
    );
    let meta = [deck.date, deck.title, deck.source, deck.context]
        .map(protected)
        .join(";");
    for w in &deck.widgets {
        let p = pages(w);
        let before = [&p[..], w.section, w.title, kind(w.kind)]
            .map(protected)
            .join(";");
        let num = |n: f64| n.to_string().replace('.', ",");
        let caption = protected(w.caption);
        let total = w.value.map(num).unwrap_or_else(|| shown(w, "N/D"));
        for i in 0..w.rows.len().max(1) {
            let (label, value) = w
                .rows
                .get(i)
                .map(|(s, n)| (protected(s), num(*n)))
                .unwrap_or_default();
            let total = if i == 0 { total.as_str() } else { "" };
            let _ = write!(out, "{before};{total};{caption};{label};{value};{meta}\r\n");
            if out.len() > LIMIT {
                return Err(LARGE.into());
            }
        }
    }
    Ok(out)
}

// Coordonnées communes sur une surface de 1 280 × 720, du fond au premier plan.
const INK: &str = "112541";
const MUTED: &str = "465D78";
const LINE: &str = "DDE6F0";
const ACCENT: &str = "087C81";
const WHITE: &str = "FFFFFF";
const PALETTE: [&str; 20] = [
    "148377", "D87B23", "914AB7", "B34262", "5488BD", "3D4D65", "4C65CC", "7C8B2E", "CA6025",
    "2B6873", "882D56", "7565DE", "C0921D", "0893AA", "D85B76", "604284", "6B763C", "244698",
    "AA6340", "886A91",
];
#[derive(Copy, Clone)]
struct Rect(f64, f64, f64, f64);
enum Shape {
    Box(Rect),
    Polygon(Vec<(f64, f64)>),
    /// Plusieurs contours, évidés quand ils se recouvrent.
    Area(Vec<Vec<(f64, f64)>>),
    Text {
        area: Rect,
        bold: bool,
        content: String,
    },
}
// Le second champ place les graphiques Office : ils remplacent le dessin du widget.
#[derive(Default)]
struct Scene<'a>(Vec<(&'a str, Shape)>, Vec<(usize, Rect)>);
fn unit(c: char) -> f64 {
    match c {
        ' ' | '.' | ',' | ':' | ';' | '!' | 'l' | 'i' | 'I' | '\'' | '|' => 0.32,
        'f' | 't' | 'r' | '(' | ')' | '-' => 0.42,
        'm' | 'M' | 'w' | 'W' | '@' | '%' | '…' | 'Œ' => 0.98,
        '0'..='9' => 0.58,
        c if c.is_uppercase() => 0.77,
        c if c as u32 > 0x2ff => 1.0,
        _ => 0.61,
    }
}
fn width(s: &str) -> f64 {
    s.chars().map(unit).sum()
}
fn clip(s: &str, max: f64) -> String {
    let short = s.replace(['\n', '\t', '\r'], " ");
    if width(&short) <= max {
        return short;
    }
    let mut used = 1.;
    let mut result: String = short
        .chars()
        .take_while(|c| {
            used += unit(*c);
            used <= max
        })
        .collect();
    if max >= 1. {
        result.push('…')
    }
    result
}
impl<'a> Scene<'a> {
    fn fill(&mut self, c: &'a str, r: Rect) {
        if r.2 > 0. && r.3 > 0. {
            self.0.push((c, Shape::Box(r)))
        }
    }
    fn text(&mut self, c: &'a str, r: Rect, bold: bool, s: &str) {
        let s = clip(s, r.2 / r.3);
        if !s.is_empty() {
            self.0.push((
                c,
                Shape::Text {
                    area: r,
                    bold,
                    content: s,
                },
            ))
        }
    }
    fn polygon(&mut self, c: &'a str, p: Vec<(f64, f64)>) {
        self.0.push((c, Shape::Polygon(p)))
    }
    fn mark(&mut self, c: &'a str, m: &Mark<'a>, x: f64, y: f64, size: f64) {
        let at = |middle: f64, v: f64| middle + (v - 50.) * size / 100.;
        let points = m.points.iter().map(|p| (at(x, p.0), at(y, p.1)));
        self.polygon(c, points.collect());
    }
    fn segment(&mut self, c: &'a str, a: (f64, f64), b: (f64, f64)) {
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let length = x.hypot(y).max(0.01);
        let (dx, dy) = (-y / length * 1.6, x / length * 1.6);
        self.polygon(
            c,
            vec![
                (a.0 + dx, a.1 + dy),
                (b.0 + dx, b.1 + dy),
                (b.0 - dx, b.1 - dy),
                (a.0 - dx, a.1 - dy),
            ],
        );
    }
    fn widget(&mut self, w: &Widget<'a>, r: Rect, native: Option<usize>) {
        let Rect(x, y, dx, dy) = r;
        self.fill(LINE, r);
        self.fill(WHITE, Rect(x + 1., y + 1., dx - 2., dy - 2.));
        self.fill(w.color, Rect(x, y, dx.min(74.), 3.));
        let pad = (dx / 18.).min(dy / 10.).clamp(4., 20.);
        let wide = dx - 2. * pad;
        let left = x + pad;
        let title_size = (dy / 8.).min(dx / 12.).clamp(7., 20.);
        let top = y + pad + 2.;
        self.text(INK, Rect(left, top, wide, title_size), true, w.title);
        let v = shown(w, "N/D");
        let vsize = (dy * 0.26).min(76.).min(wide / width(&v).max(1.)).max(8.);
        let remaining = dy - pad * 2. - title_size - 4.;
        let caption = if w.caption.is_empty() {
            w.section
        } else {
            w.caption
        };
        let foot = if remaining >= 52. && !caption.is_empty() {
            18.
        } else {
            0.
        };
        if foot > 0. {
            self.text(
                MUTED,
                Rect(left, y + dy - pad - 12., wide, 13.),
                false,
                caption,
            );
        }
        let chart = Rect(left, top + title_size + 5., wide, remaining - foot - 7.);
        if w.kind == "number" || w.visible.is_empty() || chart.3 < 42. || wide < 116. {
            let size = vsize.min((y + dy - pad - foot - top - title_size - 1.).max(7.));
            self.text(
                INK,
                Rect(
                    left,
                    top + title_size + (remaining - foot - size).max(0.) / 2.,
                    wide,
                    size,
                ),
                true,
                &v,
            );
            return;
        }
        if let Some(index) = native.filter(|_| charts::fits(w) && chart.3 >= 100. && wide >= 150.) {
            let mut note = format!("Total {v}");
            if w.hidden > 0 {
                let _ = write!(note, " · {} lignes sur {}", w.visible.len(), w.rows.len());
            }
            self.text(MUTED, Rect(chart.0, chart.1, wide, 13.), true, &note);
            self.1.push((index, Rect(chart.0, chart.1 + 18., wide, chart.3 - 18.)));
            return;
        }
        match w.kind {
            "ring"
                if wide >= 205.
                    && chart.3 >= 90.
                    && w.visible.len() <= PALETTE.len() + 1
                    && chart.3 >= w.visible.len() as f64 * 20.
                    && w.visible.iter().all(|r| r.1 >= 0.)
                    && w.visible.iter().any(|r| r.1 > 0.) =>
            {
                self.ring(w, chart)
            }
            "column" | "line" if chart.3 >= 90. && wide >= 150. => self.plot(w, chart),
            _ => self.list(w, chart),
        }
    }
    fn list(&mut self, w: &Widget<'a>, Rect(x, y, dx, dy): Rect) {
        let n = w.visible.len().min((dy / 20.) as usize).clamp(1, 21);
        let total = w.visible.len() + w.hidden;
        let overflow = n < total;
        let stride = ((dy - if overflow { 16. } else { 0. }) / n as f64).min(42.);
        let size = (stride * 0.62).clamp(9., 16.);
        let bar = w.kind != "table" && dx > 190. && w.visible.iter().all(|r| r.1 >= 0.);
        let max = w.visible.iter().map(|r| r.1.abs()).fold(1_f64, f64::max);
        let column = dx * (if bar { 0.42 } else { 0.64 });
        let vwidth = dx * (if bar { 0.21 } else { 0.34 });
        let track = dx - column - vwidth - 20.;
        let start = if w.kind == "line" {
            w.visible.len() - n
        } else {
            0
        };
        for (i, (label, value)) in w.visible[start..start + n].iter().enumerate() {
            let sy = y + i as f64 * stride;
            if !bar && i % 2 == 0 {
                self.fill("F2F6FB", Rect(x, sy, dx, stride));
            }
            let line = sy + (stride - size) / 2.;
            self.text(INK, Rect(x + 3., line, column - 5., size), false, label);
            if bar {
                self.fill(
                    "EBF0F6",
                    Rect(x + column, sy + stride / 2. - 5., track, 10.),
                );
                self.fill(
                    w.color,
                    Rect(
                        x + column,
                        sy + stride / 2. - 5.,
                        track * value.abs() / max,
                        10.,
                    ),
                );
            }
            self.text(
                INK,
                Rect(x + dx - vwidth, line, vwidth, size),
                true,
                &fr(*value),
            );
        }
        if overflow {
            self.text(
                MUTED,
                Rect(x, y + dy - 12., dx, 11.),
                false,
                &format!("Aperçu de {n} lignes sur {total}"),
            );
        }
    }
    fn ring(&mut self, w: &Widget<'a>, Rect(x, y, dx, dy): Rect) {
        let radius = (dx * 0.216).min(dy / 2. - 3.);
        let (cx, cy) = (x + radius, y + dy / 2.);
        let start = x + radius * 2. + 15.;
        let free = x + dx - start;
        let total: f64 = w.visible.iter().map(|r| r.1).sum();
        let n = w.visible.len();
        let step = (dy / n as f64).min(28.);
        let mut angle = -std::f64::consts::FRAC_PI_2;
        for i in 0..n {
            let (label, value) = (w.visible[i].0.as_str(), w.visible[i].1);
            let mark = w.marks.get(i);
            let color = match mark {
                Some(m) => m.color,
                None if i == 0 => w.color,
                None => PALETTE[i - 1],
            };
            let delta = value / total * std::f64::consts::TAU;
            if delta > 0. {
                let steps = (delta * 16.).ceil() as usize;
                let point = |k: usize, r: f64| {
                    let a = angle + delta * k as f64 / steps as f64;
                    (cx + radius * r * a.cos(), cy + radius * r * a.sin())
                };
                self.polygon(
                    color,
                    (0..=steps)
                        .map(|k| point(k, 1.))
                        .chain((0..=steps).rev().map(|k| point(k, 0.68)))
                        .collect(),
                );
                // Un secteur trop mince ne porte pas de forme. Sa légende la garde.
                if let Some(m) = mark.filter(|_| value / total >= 0.05) {
                    let (a, r) = (angle + delta / 2., radius * 0.84);
                    self.mark(WHITE, m, cx + r * a.cos(), cy + r * a.sin(), radius * 0.17);
                }
                angle += delta;
            }
            let ly = cy + (i as f64 - n as f64 / 2.) * step;
            match mark {
                Some(m) => self.mark(color, m, start + 5., ly + 12., 11.),
                None => self.fill(color, Rect(start, ly + 7., 10., 10.)),
            }
            let sz = (free / 14.).clamp(9., 15.);
            self.text(
                INK,
                Rect(start + 16., ly + 5., free * 0.66 - 18., sz),
                false,
                label,
            );
            self.text(
                INK,
                Rect(start + free * 0.66, ly + 5., free * 0.34, sz),
                true,
                &fr(value),
            );
        }
        // Le centre décrit l'indicateur entier, même si les secteurs
        // montrent seulement quelques catégories ou des moyennes.
        let s = shown(w, "N/D");
        let size = (radius * 1.15 / width(&s)).clamp(9., 36.);
        self.text(
            INK,
            Rect(
                cx - (width(&s) * size / 2.).min(radius * 0.58),
                cy - size / 2.,
                radius * 1.18,
                size,
            ),
            true,
            &s,
        );
    }
    fn plot(&mut self, w: &Widget<'a>, Rect(x, y, dx, dy): Rect) {
        let n = w.visible.len().min((dx / 42.) as usize).clamp(1, 21);
        let start = if w.kind == "line" {
            w.visible.len() - n
        } else {
            0
        };
        let sample = &w.visible[start..start + n];
        let low = sample.iter().map(|r| r.1).fold(0., f64::min);
        let high = sample.iter().map(|r| r.1).fold(0., f64::max);
        let total = w.visible.len() + w.hidden;
        let bottom = y + dy - if total > n { 39. } else { 21. };
        let top = y + 21.;
        let level = |v: f64| bottom - (bottom - top) * (v - low) / (high - low).max(1e-12);
        let stride = dx / n as f64;
        let mut last = None;
        self.fill(LINE, Rect(x, level(0.), dx, 1.));
        for (i, (_, v)) in sample.iter().enumerate() {
            let left = x + i as f64 * stride;
            let (cx, cy) = (left + stride / 2., level(*v));
            if w.kind == "line" {
                if let Some(p) = last {
                    self.segment(w.color, p, (cx, cy));
                }
                last = Some((cx, cy));
                self.fill(w.color, Rect(cx - 4., cy - 4., 8., 8.));
            } else {
                self.fill(
                    w.color,
                    Rect(
                        cx - stride * 0.27,
                        cy.min(level(0.)),
                        stride * 0.54,
                        (cy - level(0.)).abs(),
                    ),
                );
            }
        }
        // Écrire les valeurs en dernier pour qu’une courbe pentue ne barre pas le texte.
        for (i, (label, v)) in sample.iter().enumerate() {
            let cx = x + (i as f64 + 0.5) * stride;
            let text = fr(*v);
            let wide = (width(&text) * 13. + 1.).min(stride - 4.);
            let left = cx - wide / 2.;
            let cy = level(*v);
            let line = if *v < 0. && w.kind == "column" && cy + 20. < bottom {
                cy + 4.
            } else {
                cy - 20.
            };
            self.fill(WHITE, Rect(left - 1., line - 1., wide + 2., 15.));
            self.text(INK, Rect(left, line, wide, 13.), true, &text);
            let lab_width = (width(label) * 12. + 1.).min(stride - 4.);
            self.text(
                MUTED,
                Rect(cx - lab_width / 2., bottom + 5., lab_width, 12.),
                false,
                label,
            );
        }
        if total > n {
            self.text(
                MUTED,
                Rect(x, y + dy - 12., dx, 11.),
                false,
                &format!("Aperçu de {n} points sur {total}"),
            );
        }
    }
}

fn context_lines(d: &Deck) -> Vec<String> {
    if width(d.source) <= 46. && width(d.context) <= 72. && width(d.date) <= 19. {
        return Vec::new();
    }
    let mut lines = Vec::new();
    for s in [d.source, d.date, d.context] {
        let mut line = String::new();
        let mut used = 0.;
        for c in s.chars() {
            if c == '\n' || used + unit(c) > 64. {
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                used = 0.;
                if c == '\n' {
                    continue;
                }
            }
            line.push(c);
            used += unit(c);
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}
fn scenes<'a>(d: &Deck<'a>, append_context: bool, native: bool) -> Vec<Scene<'a>> {
    let extra = if append_context {
        context_lines(d)
    } else {
        Vec::new()
    };
    let total = d.slides.len() + extra.len().div_ceil(19);
    let mut result = Vec::new();
    for i in 0..total {
        let page = d.slides.get(i);
        let mut s = Scene::default();
        s.fill("F2F6FB", Rect(0., 0., 1280., 720.));
        s.fill(INK, Rect(0., 0., 1280., 100.));
        s.fill("41D4C0", Rect(0., 0., 9., 100.));
        s.text("63E4D0", Rect(36., 15., 150., 15.), true, "WAPTEXT");
        s.text("DCEAF8", Rect(150., 15., 930., 15.), false, d.title);
        s.text(
            "DCEAF8",
            Rect(1148., 15., 116., 16.),
            true,
            &format!("{:02} / {:02}", i + 1, total),
        );
        let title = page.map(|p| p.title).unwrap_or("Contexte du relevé");
        let size = (1190. / width(title).max(1.)).clamp(18., 34.);
        s.text(WHITE, Rect(35., 44., 1210., size), true, title);
        if i == 0 {
            s.text("FFD27A", Rect(35., 82., 1210., 13.), true, d.warning);
        }
        if let Some(page) = page {
            for (item, [x, y, w, h]) in &page.items {
                let area = Rect(
                    32. + 1.216 * x,
                    114. + 0.549 * y,
                    1.216 * w - 6.,
                    0.549 * h - 6.,
                );
                match item {
                    Item::Widget(j) => s.widget(&d.widgets[*j], area, native.then_some(*j)),
                    Item::Text(t) => s.prose(t, area),
                    Item::Map => {
                        if let Some(map) = &d.map {
                            s.map(map, area)
                        }
                    }
                }
            }
        } else {
            let offset = (i - d.slides.len()) * 19;
            for (j, line) in extra.iter().skip(offset).take(19).enumerate() {
                s.text(
                    INK,
                    Rect(42., 122. + j as f64 * 27., 1188., 18.),
                    false,
                    line,
                );
            }
        }
        s.fill(LINE, Rect(32., 670., 1216., 1.));
        s.text(ACCENT, Rect(35., 686., 240., 12.), true, d.date);
        s.text(MUTED, Rect(285., 686., 950., 12.), false, d.source);
        s.text(MUTED, Rect(35., 702., 1180., 11.), false, d.context);
        result.push(s);
    }
    result
}
fn svg(out: &mut String, shapes: Vec<(&str, Shape)>) {
    for (c, shape) in shapes {
        match shape {
            Shape::Box(Rect(x, y, w, h)) => {
                let _ = write!(
                    out,
                    r##"<rect fill="#{c}" x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}"/>"##
                );
            }
            Shape::Area(rings) => {
                let _ = write!(out, r##"<path fill="#{c}" fill-rule="evenodd" stroke="#fff" stroke-width=".8" d=""##);
                for ring in rings {
                    for (i, (x, y)) in ring.into_iter().enumerate() {
                        let _ = write!(out, "{}{x:.1} {y:.1}", if i == 0 { 'M' } else { 'L' });
                    }
                    out.push('Z');
                }
                out.push_str("\"/>");
            }
            Shape::Polygon(points) => {
                let _ = write!(out, r##"<polygon fill="#{c}" points=""##);
                for (x, y) in points {
                    let _ = write!(out, "{x:.2},{y:.2} ");
                }
                out.push_str("\"/>");
            }
            Shape::Text {
                area: Rect(x, y, _, f),
                bold,
                content,
            } => {
                let _ = write!(
                    out,
                    r##"<text fill="#{c}" x="{x:.2}" y="{:.2}" font-size="{f:.2}" font-weight="{}">{}</text>"##,
                    y + 0.84 * f,
                    if bold { 700 } else { 400 },
                    xml(&content)
                );
            }
        }
    }
}
fn html(d: &Deck) -> Result<String> {
    let mut out = format!(
        r#"<!doctype html><html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'"><title>{}</title>"#,
        xml(d.title)
    );
    out.push_str(r#"<style>*{box-sizing:border-box}body{margin:0 auto;background:#e8eef5;color:#112541;font:16px/1.45 'Segoe UI',Arial,sans-serif;max-width:1440px}nav{background:#112541;color:white;padding:13px 22px;display:flex;flex-wrap:wrap;gap:12px;align-items:center}nav a{color:#7aebdb;text-decoration:none;padding:4px 8px}a:focus,a:hover{text-decoration:underline}figure{margin:22px 0;box-shadow:0 6px 21px #11254119}svg{display:block;width:100%;height:auto;font-family:Arial,sans-serif}article{padding:3% 5%;background:#fff;overflow-wrap:anywhere}h1{font-size:30px}h2{font-size:23px;margin:6px 0}article p{white-space:pre-wrap;color:#465d78}article a,small{color:#087c81;font-weight:650}section{border-top:2px solid #dce5ef;margin:28px 0;padding-top:20px}strong{font-variant-numeric:tabular-nums}table{width:100%;border-collapse:collapse;table-layout:fixed}td,th{text-align:left;padding:.45em .7em}tr:nth-child(even){background:#f2f6fb}th{background:#112541;color:#fff}td:last-child,th:last-child{width:28%;text-align:right;font-variant-numeric:tabular-nums}@page{size:320mm 180mm;margin:0}@media print{body{max-width:none;print-color-adjust:exact}nav,a{display:none}figure{margin:0;box-shadow:none;break-after:page}tr,h2{break-inside:avoid}h2{break-after:avoid}}</style></head><body><nav id="debut" aria-label="Diapositives"><b>WAPTEXT</b>"#);
    for i in 1..=d.slides.len() {
        let _ = write!(out, r##"<a href="#p{i}">{i:02}</a>"##);
    }
    out.push_str(r##"<a href="#donnees">Données détaillées</a></nav><main>"##);
    for (i, s) in scenes(d, false, false).into_iter().enumerate() {
        let _ = write!(
            out,
            r#"<figure id="p{}"><svg role="img" aria-label="{}" viewBox="0 0 1280 720">"#,
            i + 1,
            xml(d.slides[i].title)
        );
        svg(&mut out, s.0);
        out.push_str("</svg></figure>");
    }
    let _ = write!(
        out,
        r#"<article id="donnees"><small>WAPTEXT · DONNÉES DÉTAILLÉES</small><h1>{}</h1><p>{} · {}</p><p>{}</p>"#,
        xml(d.title),
        xml(d.source),
        xml(d.date),
        xml(d.context)
    );
    // Le texte d’une page peut dépasser son cadre. Il figure ici en entier.
    for (i, slide) in d.slides.iter().enumerate() {
        for (item, _) in &slide.items {
            if let Item::Text(t) = item {
                let _ = write!(out, "<section><small>Texte · Diapo {}</small><h2>{}</h2><p>{}</p></section>", i + 1, xml(t.title), xml(t.text));
            }
        }
    }
    for w in &d.widgets {
        let _ = write!(
            out,
            "<section><small>{} · Diapos {}</small><h2>{}</h2><strong>{}</strong><p>{}</p>",
            xml(w.section),
            pages(w),
            xml(w.title),
            shown(w, "N/D"),
            xml(w.caption)
        );
        if !w.rows.is_empty() {
            out.push_str("<table><thead><tr><th>Libellé</th><th>Valeur</th></tr></thead><tbody>");
            for (label, n) in &w.rows {
                let _ = write!(out, "<tr><td>{}</td><td>{}</td></tr>", xml(label), fr(*n));
                if out.len() > LIMIT {
                    return Err(LARGE.into());
                }
            }
            out.push_str("</tbody></table>");
        }
        out.push_str(r##"<a href="#debut">Retour aux diapositives</a></section>"##);
    }
    out.push_str("</article></main></body></html>");
    Ok(out)
}

// PDF vectoriel sans fichier de police externe. Helvetica en WinAnsi préserve
// les accents français et le texte reste sélectionnable.
fn winansi(c: char) -> u8 {
    match c {
        ' '..='~' | '\u{a0}'..='ÿ' => c as u8,
        '\u{202f}' | '\u{2009}' => b' ',
        '−' => b'-',
        _ => "€?‚ƒ„…†‡ˆ‰Š‹Œ?Ž??‘’“”•–—˜™š›œ?žŸ"
            .chars()
            .position(|v| v == c)
            .map(|i| 128 + i as u8)
            .unwrap_or(b'?'),
    }
}
fn object(out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &str) {
    offsets.push(out.len());
    let _ = writeln!(out, "{} 0 obj\n{}\nendobj", offsets.len(), body);
}
fn pdf(d: &Deck) -> Result<Vec<u8>> {
    let pages = scenes(d, true, false);
    let mut out = b"%PDF-1.4\n%\xd0\xd1\xd2\xd3\n".to_vec();
    let mut offsets = Vec::new();
    object(&mut out, &mut offsets, "<< /Type /Catalog /Pages 2 0 R >>");
    let kids = (0..pages.len())
        .map(|i| format!("{} 0 R ", 5 + i * 2))
        .collect::<String>();
    object(
        &mut out,
        &mut offsets,
        &format!("<< /Type /Pages /Count {} /Kids [{kids}] >>", pages.len()),
    );
    for font in ["Helvetica", "Helvetica-Bold"] {
        object(
            &mut out,
            &mut offsets,
            &format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{font} /Encoding /WinAnsiEncoding >>"
            ),
        );
    }
    for (i, s) in pages.into_iter().enumerate() {
        object(&mut out,&mut offsets,&format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 907.086614 510.23622] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",6+2*i));
        let mut stream = "0.708661417 0 0 0.708661417 0 0 cm\n".to_owned();
        for (c, shape) in s.0 {
            for k in [0, 2, 4] {
                let n = u8::from_str_radix(&c[k..k + 2], 16).map_err(|_| BAD)?;
                let _ = write!(stream, "{:.4} ", f64::from(n) / 255.);
            }
            stream.push_str("rg ");
            match shape {
                Shape::Box(Rect(x, y, w, h)) => {
                    let _ = writeln!(stream, "{x:.2} {:.2} {w:.2} {h:.2} re f", 720. - y - h);
                }
                Shape::Area(rings) => {
                    stream.push_str("1 1 1 RG .8 w ");
                    for ring in rings {
                        for (k, (x, y)) in ring.into_iter().enumerate() {
                            let op = if k == 0 { "m" } else { "l" };
                            let _ = write!(stream, "{x:.1} {:.1} {op} ", 720. - y);
                        }
                        stream.push_str("h ");
                    }
                    stream.push_str("B*\n");
                }
                Shape::Polygon(points) => {
                    for (k, (x, y)) in points.into_iter().enumerate() {
                        let _ = write!(
                            stream,
                            "{x:.2} {:.2} {} ",
                            720. - y,
                            if k == 0 { "m" } else { "l" }
                        );
                    }
                    stream.push_str("h f\n");
                }
                Shape::Text {
                    area: Rect(x, y, _, size),
                    bold,
                    content,
                } => {
                    let _ = write!(
                        stream,
                        "BT /F{} {size:.2} Tf {x:.2} {:.2} Td (",
                        if bold { 2 } else { 1 },
                        720. - y - size * 0.84
                    );
                    // WinAnsi ne contient pas les signes de comparaison des seuils.
                    let content = content
                        .replace('≥', ">=")
                        .replace('→', ">")
                        .replace('≤', "<=")
                        .replace('≠', "!=")
                        .replace('\u{202f}', "\u{a0}");
                    for b in content.chars().map(winansi) {
                        if b.is_ascii_graphic() && !matches!(b, b'(' | b')' | b'\\') {
                            stream.push(b as char)
                        } else {
                            let _ = write!(stream, "\\{b:03o}");
                        }
                    }
                    stream.push_str(") Tj ET\n");
                }
            }
        }
        object(
            &mut out,
            &mut offsets,
            &format!("<< /Length {} >>\nstream\n{stream}endstream", stream.len()),
        );
        if out.len() > LIMIT {
            return Err(LARGE.into());
        }
    }
    let start = out.len();
    let size = offsets.len() + 1;
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for n in offsets {
        let _ = writeln!(out, "{n:010} 00000 n ");
    }
    let _ = writeln!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF"
    );
    Ok(out)
}

// Les deux fichiers Office contiennent seulement des pièces XML et des
// relations internes. Aucune macro, source externe ou formule calculée.
const PKG: &str = "http://schemas.openxmlformats.org/package/2006";
const DOC: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const OFFICE_ERR: &str = "Création du document Office impossible.";
struct Office {
    zip: zip::ZipWriter<Cursor<Vec<u8>>>,
    types: String,
    size: usize,
}
impl Office {
    fn new(root: &str) -> Result<Self> {
        let mut writer = Self {
            zip: zip::ZipWriter::new(Cursor::new(Vec::new())),
            types: format!(
                r#"<Types xmlns="{PKG}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>"#
            ),
            size: 0,
        };
        writer.rels("_rels/.rels", &[("officeDocument", root.to_owned())])?;
        Ok(writer)
    }
    fn part(&mut self, path: &str, kind: &str, body: &str) -> Result<()> {
        self.size += body.len();
        if self.size > LIMIT {
            return Err(LARGE.into());
        }
        if !kind.is_empty() {
            let _ = write!(
                self.types,
                r#"<Override PartName="/{path}" ContentType="application/vnd.openxmlformats-officedocument.{kind}+xml"/>"#
            );
        }
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        self.zip.start_file(path, opt).map_err(|_| OFFICE_ERR)?;
        self.zip
            .write_all(XML.as_bytes())
            .and_then(|_| self.zip.write_all(body.as_bytes()))
            .map_err(|_| OFFICE_ERR.to_owned())
    }
    fn rels(&mut self, path: &str, rels: &[(&str, String)]) -> Result<()> {
        let mut body = format!(r#"<Relationships xmlns="{PKG}/relationships">"#);
        for (i, (kind, target)) in rels.iter().enumerate() {
            let _ = write!(
                body,
                r#"<Relationship Id="rId{}" Type="{DOC}/{kind}" Target="{target}"/>"#,
                i + 1
            );
        }
        body.push_str("</Relationships>");
        self.part(path, "", &body)
    }
    /// Classeur joint à un graphique. PowerPoint l’ouvre avec « Modifier les données ».
    fn book(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.size += bytes.len();
        if self.size > LIMIT {
            return Err(LARGE.into());
        }
        if !self.types.contains(r#"Extension="xlsx""#) {
            // Les types par défaut précèdent les exceptions.
            let at = self.types.find("<Override").unwrap_or(self.types.len());
            self.types.insert_str(at, r#"<Default Extension="xlsx" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"/>"#);
        }
        self.zip
            .start_file(path, zip::write::SimpleFileOptions::default())
            .map_err(|_| OFFICE_ERR)?;
        self.zip.write_all(bytes).map_err(|_| OFFICE_ERR.to_owned())
    }
    fn finish(mut self) -> Result<Vec<u8>> {
        let types = std::mem::take(&mut self.types) + "</Types>";
        self.part("[Content_Types].xml", "", &types)?;
        Ok(self.zip.finish().map_err(|_| OFFICE_ERR)?.into_inner())
    }
}
const SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
fn styles() -> String {
    let mut out = format!(r#"<styleSheet xmlns="{SHEET}"><fonts count="3">"#);
    for (size, color, bold) in [(11, INK, ""), (11, WHITE, "<b/>"), (15, WHITE, "<b/>")] {
        let _ = write!(
            out,
            r#"<font>{bold}<sz val="{size}"/><color rgb="FF{color}"/><name val="Calibri"/></font>"#
        );
    }
    out.push_str(r#"</fonts><fills count="5"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill>"#);
    for color in [INK, ACCENT, "F1F6FB"] {
        let _ = write!(
            out,
            r#"<fill><patternFill patternType="solid"><fgColor rgb="FF{color}"/><bgColor indexed="64"/></patternFill></fill>"#
        );
    }
    out.push_str(r#"</fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="5">"#);
    for (font, fill, wrap) in [(0, 0, 0), (2, 2, 0), (1, 3, 0), (0, 4, 0), (0, 0, 1)] {
        let _ = write!(
            out,
            r#"<xf numFmtId="0" fontId="{font}" fillId="{fill}" borderId="0" xfId="0" applyFont="1" applyFill="1" applyAlignment="1"><alignment vertical="center" wrapText="{wrap}"/></xf>"#
        );
    }
    out.push_str(r#"</cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#);
    out
}
fn sheet(widths: &[usize]) -> String {
    let mut out = format!(
        r#"<worksheet xmlns="{SHEET}"><sheetPr><pageSetUpPr fitToPage="1"/></sheetPr><sheetViews><sheetView showGridLines="0" workbookViewId="0"><pane ySplit="2" topLeftCell="A3" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><sheetFormatPr defaultRowHeight="19"/><cols>"#
    );
    for (i, w) in widths.iter().enumerate() {
        let _ = write!(
            out,
            r#"<col min="{0}" max="{0}" width="{w}" customWidth="1"/>"#,
            i + 1
        );
    }
    out.push_str("</cols><sheetData>");
    out
}
fn cell(out: &mut String, col: char, row: usize, style: u8, s: &str) {
    // Empêcher le décodage implicite des séquences Excel telles que _x000A_.
    let mut literal = String::new();
    for (i, ch) in s.char_indices() {
        if ch == '_'
            && s[i..].get(..7).is_some_and(|t| {
                t.starts_with("_x")
                    && t.ends_with('_')
                    && t.as_bytes()[2..6].iter().all(u8::is_ascii_hexdigit)
            })
        {
            literal.push_str("_x005F_");
        } else {
            literal.push(ch)
        }
    }
    let _ = write!(
        out,
        r#"<c r="{col}{row}" s="{style}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
        xml(&literal)
    );
}
fn numeric(out: &mut String, col: char, row: usize, style: u8, n: f64) {
    let _ = write!(out, r#"<c r="{col}{row}" s="{style}"><v>{n}</v></c>"#);
}
fn header(out: &mut String, name: &str, cols: &[&str]) {
    out.push_str(r#"<row r="1" ht="32" customHeight="1">"#);
    cell(out, 'A', 1, 1, name);
    out.push_str(r#"</row><row r="2" ht="25" customHeight="1">"#);
    for (i, s) in cols.iter().enumerate() {
        cell(out, (b'A' + i as u8) as char, 2, 2, s)
    }
    out.push_str("</row>");
}
fn xlsx(d: &Deck) -> Result<Vec<u8>> {
    let mut book = Office::new("xl/workbook.xml")?;
    let groups = if d.sections { sections(d) } else { Vec::new() };
    let mut tabs = r#"<sheet name="Présentation" sheetId="1" r:id="rId1"/><sheet name="Données" sheetId="2" r:id="rId2"/>"#.to_owned();
    let mut links = vec![
        ("worksheet", "worksheets/sheet1.xml".to_owned()),
        ("worksheet", "worksheets/sheet2.xml".to_owned()),
        ("styles", "styles.xml".to_owned()),
    ];
    for (i, (name, _)) in groups.iter().enumerate() {
        let _ = write!(tabs, r#"<sheet name="{}" sheetId="{}" r:id="rId{}"/>"#, xml(name), i + 3, i + 4);
        links.push(("worksheet", format!("worksheets/sheet{}.xml", i + 3)));
    }
    book.part("xl/workbook.xml", "spreadsheetml.sheet.main", &format!(r#"<workbook xmlns="{SHEET}" xmlns:r="{DOC}"><sheets>{tabs}</sheets></workbook>"#))?;
    book.rels("xl/_rels/workbook.xml.rels", &links)?;
    book.part("xl/styles.xml", "spreadsheetml.styles", &styles())?;
    let mut intro = sheet(&[25, 100]);
    header(
        &mut intro,
        &format!("WAPTEXT    /    {}", d.title),
        &["Relevé", "Périmètre et composition"],
    );
    let mut row = 3;
    let mut detail = |key: &str, s: &str| {
        let _ = write!(intro, r#"<row r="{row}">"#);
        cell(&mut intro, 'A', row, 3, key);
        cell(&mut intro, 'B', row, 4, s);
        intro.push_str("</row>");
        row += 1;
    };
    detail("Source", d.source);
    detail("Date", d.date);
    for (i, s) in d.context.lines().enumerate() {
        for (k, chunk) in s.chars().collect::<Vec<_>>().chunks(500).enumerate() {
            detail(
                if i == 0 && k == 0 { "Contexte" } else { "" },
                &chunk.iter().collect::<String>(),
            );
        }
    }
    for (i, slide) in d.slides.iter().enumerate() {
        detail(&format!("Diapo {:02}", i + 1), slide.title);
        for (item, _) in &slide.items {
            if let Item::Text(t) = item {
                detail(t.title, t.text);
            }
        }
    }
    if !d.warning.is_empty() {
        detail("À vérifier", d.warning);
    }
    detail("Données","Le second onglet contient les indicateurs dans l’ordre de leur première apparition. Les valeurs d’un même indicateur ne sont comptées qu’une fois.");
    intro.push_str(r#"</sheetData><mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells><pageMargins left="0.35" right="0.35" top="0.45" bottom="0.45" header="0.2" footer="0.2"/><pageSetup paperSize="9" orientation="landscape" fitToWidth="1" fitToHeight="0"/></worksheet>"#);
    book.part(
        "xl/worksheets/sheet1.xml",
        "spreadsheetml.worksheet",
        &intro,
    )?;
    let all = d.widgets.iter().collect::<Vec<_>>();
    book.part("xl/worksheets/sheet2.xml", "spreadsheetml.worksheet", &grid(d, d.title, &all)?)?;
    for (i, (name, widgets)) in groups.iter().enumerate() {
        book.part(
            &format!("xl/worksheets/sheet{}.xml", i + 3),
            "spreadsheetml.worksheet",
            &grid(d, name, widgets)?,
        )?;
    }
    book.finish()
}
/// Une feuille par section, dans l’ordre du tableau. Excel refuse 32 signes, `[]:*?/\`, un nom
/// déjà pris ou une apostrophe au bord.
fn sections<'d, 'a>(d: &'d Deck<'a>) -> Vec<(String, Vec<&'d Widget<'a>>)> {
    let mut groups: Vec<(&str, Vec<&Widget>)> = Vec::new();
    for w in &d.widgets {
        match groups.iter_mut().find(|(name, _)| *name == w.section) {
            Some((_, list)) => list.push(w),
            None => groups.push((w.section, vec![w])),
        }
    }
    let mut used = vec!["présentation".to_owned(), "données".to_owned(), "history".to_owned()];
    let named = |(name, list): (&str, Vec<_>)| {
        let clean: String = name.chars().map(|c| if c.is_control() || "[]:*?/\\".contains(c) { ' ' } else { c }).collect();
        let clean = clean.trim_matches(|c: char| c.is_whitespace() || c == '\'');
        let base = if clean.is_empty() { "Indicateurs" } else { clean };
        let mut n = 1;
        let title = loop {
            let end = if n == 1 { String::new() } else { format!(" ({n})") };
            let title = base.chars().take(31 - end.len()).collect::<String>().trim_end_matches([' ', '\'']).to_owned() + &end;
            if !used.contains(&title.to_lowercase()) {
                break title;
            }
            n += 1;
        };
        used.push(title.to_lowercase());
        (title, list)
    };
    groups.into_iter().map(named).collect()
}
fn grid(d: &Deck, title: &str, widgets: &[&Widget]) -> Result<String> {
    let mut out = sheet(&[14, 24, 40, 18, 16, 48, 42, 16, 24]);
    header(
        &mut out,
        &format!(
            "WAPTEXT    /    {} indicateurs    /    {}",
            widgets.len(),
            title
        ),
        &HEADERS,
    );
    let mut row = 2;
    for w in widgets {
        let p = pages(w);
        for i in 0..w.rows.len().max(1) {
            row += 1;
            let style = if row % 2 == 0 { 3 } else { 0 };
            let _ = write!(out, r#"<row r="{row}">"#);
            for (col, s) in [
                ('A', p.as_str()),
                ('B', w.section),
                ('C', w.title),
                ('D', kind(w.kind)),
                ('F', w.caption),
                ('I', d.date),
            ] {
                cell(&mut out, col, row, style, s);
                if col == 'D' && i == 0 {
                    if let Some(n) = w.value {
                        numeric(&mut out, 'E', row, style, n)
                    } else {
                        cell(&mut out, 'E', row, style, &shown(w, "N/D"))
                    }
                }
                if col == 'F' {
                    if let Some(&(label, n)) = w.rows.get(i) {
                        cell(&mut out, 'G', row, style, label);
                        numeric(&mut out, 'H', row, style, n);
                    }
                }
            }
            out.push_str("</row>");
            if out.len() > LIMIT {
                return Err(LARGE.into());
            }
        }
    }
    let _ = write!(
        out,
        r#"</sheetData><autoFilter ref="A2:I{row}"/><mergeCells count="1"><mergeCell ref="A1:I1"/></mergeCells><pageMargins left="0.35" right="0.35" top="0.45" bottom="0.45" header="0.2" footer="0.2"/><pageSetup paperSize="9" orientation="landscape" fitToWidth="1" fitToHeight="0"/></worksheet>"#
    );
    Ok(out)
}

const PPT: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const TREE: &str = r#"<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name="Page"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;
fn emu(n: f64) -> i64 {
    (n * 9525.).round() as i64
}
fn ppt_shape(out: &mut String, id: usize, c: &str, shape: Shape) {
    let is_text = matches!(shape, Shape::Text { .. });
    let edged = matches!(shape, Shape::Area(_));
    let rings: Vec<&Vec<(f64, f64)>> = match &shape {
        Shape::Polygon(points) => vec![points],
        Shape::Area(rings) => rings.iter().collect(),
        _ => Vec::new(),
    };
    let _ = write!(
        out,
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Objet {id}"/><p:cNvSpPr txBox="{}"/><p:nvPr/></p:nvSpPr><p:spPr>"#,
        u8::from(is_text)
    );
    let Rect(x, y, w, h) = match &shape {
        Shape::Box(r) => *r,
        Shape::Text {
            area: Rect(x, y, w, h),
            ..
        } => Rect(*x, *y - h * 0.05, *w, h * 1.35),
        Shape::Polygon(_) | Shape::Area(_) => {
            let (mut x, mut y, mut right, mut bottom) = (1280_f64, 720_f64, 0_f64, 0_f64);
            for &(a, b) in rings.iter().copied().flatten() {
                x = x.min(a);
                y = y.min(b);
                right = right.max(a);
                bottom = bottom.max(b);
            }
            Rect(x, y, right - x, bottom - y)
        }
    };
    let (cx, cy) = (emu(w).max(1), emu(h).max(1));
    let _ = write!(
        out,
        r#"<a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>"#,
        emu(x),
        emu(y)
    );
    if !rings.is_empty() {
        let _ = write!(
            out,
            r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="l" t="t" r="r" b="b"/><a:pathLst><a:path w="{cx}" h="{cy}">"#
        );
        for ring in rings {
            for (j, (a, b)) in ring.iter().enumerate() {
                let op = if j == 0 { "moveTo" } else { "lnTo" };
                let _ = write!(
                    out,
                    r#"<a:{op}><a:pt x="{}" y="{}"/></a:{op}>"#,
                    emu(a - x),
                    emu(b - y)
                );
            }
            out.push_str("<a:close/>");
        }
        out.push_str("</a:path></a:pathLst></a:custGeom>");
    } else {
        out.push_str(r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#);
    }
    let fill = format!(r#"<a:solidFill><a:srgbClr val="{c}"/></a:solidFill>"#);
    out.push_str(if is_text { "<a:noFill/>" } else { &fill });
    out.push_str(if edged {
        r#"<a:ln w="7620"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:ln></p:spPr>"#
    } else {
        "<a:ln><a:noFill/></a:ln></p:spPr>"
    });
    if let Shape::Text {
        area,
        bold,
        content,
    } = shape
    {
        let _ = write!(
            out,
            r#"<p:txBody><a:bodyPr wrap="none" lIns="0" rIns="0" tIns="0" bIns="0" anchor="t"><a:noAutofit/></a:bodyPr><a:lstStyle/><a:p><a:pPr algn="l"><a:buNone/></a:pPr><a:r><a:rPr lang="fr-FR" sz="{}" b="{}">{fill}<a:latin typeface="Arial"/></a:rPr><a:t>{}</a:t></a:r></a:p></p:txBody>"#,
            (area.3 * 75.).round() as u32,
            u8::from(bold),
            xml(&content)
        );
    }
    out.push_str("</p:sp>");
}
fn theme() -> String {
    let mut out=r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="WAPTEXT"><a:themeElements><a:clrScheme name="WAPTEXT">"#.to_owned();
    for (name, c) in [
        ("dk1", INK),
        ("lt1", WHITE),
        ("dk2", MUTED),
        ("lt2", LINE),
        ("accent1", ACCENT),
        ("accent2", PALETTE[0]),
        ("accent3", PALETTE[2]),
        ("accent4", PALETTE[3]),
        ("accent5", PALETTE[4]),
        ("accent6", PALETTE[5]),
        ("hlink", PALETTE[0]),
        ("folHlink", PALETTE[3]),
    ] {
        let _ = write!(out, r#"<a:{name}><a:srgbClr val="{c}"/></a:{name}>"#);
    }
    out.push_str(r#"</a:clrScheme><a:fontScheme name="Arial">"#);
    for f in ["majorFont", "minorFont"] {
        let _ = write!(
            out,
            r#"<a:{f}><a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface=""/></a:{f}>"#
        );
    }
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let fills = fill.repeat(3);
    let lines = format!(r#"<a:ln w="9525">{fill}</a:ln>"#).repeat(3);
    let effects = "<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(3);
    let _ = write!(
        out,
        r#"</a:fontScheme><a:fmtScheme name="WAPTEXT"><a:fillStyleLst>{fills}</a:fillStyleLst><a:lnStyleLst>{lines}</a:lnStyleLst><a:effectStyleLst>{effects}</a:effectStyleLst><a:bgFillStyleLst>{fills}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#
    );
    out
}
fn pptx(d: &Deck) -> Result<Vec<u8>> {
    let mut book = Office::new("ppt/presentation.xml")?;
    let pages = scenes(d, true, d.charts);
    let total = pages.len();
    let noted = d.slides.iter().any(|s| !s.notes.trim().is_empty());
    let mut slides = format!(
        r#"<p:presentation {PPT}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>{}<p:sldIdLst>"#,
        if noted {
            format!(r#"<p:notesMasterIdLst><p:notesMasterId r:id="rId{}"/></p:notesMasterIdLst>"#, total + 2)
        } else {
            String::new()
        }
    );
    let mut drawn = 0;
    let mut rels = vec![("slideMaster", "slideMasters/slideMaster1.xml".into())];
    book.part("ppt/theme/theme1.xml", "theme", &theme())?;
    book.part("ppt/slideMasters/slideMaster1.xml","presentationml.slideMaster",&format!(r#"<p:sldMaster {PPT}><p:cSld>{TREE}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>"#))?;
    book.rels(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        &[
            ("slideLayout", "../slideLayouts/slideLayout1.xml".into()),
            ("theme", "../theme/theme1.xml".into()),
        ],
    )?;
    book.part("ppt/slideLayouts/slideLayout1.xml","presentationml.slideLayout",&format!(r#"<p:sldLayout {PPT} type="blank" preserve="1"><p:cSld name="Page libre">{TREE}</p:spTree></p:cSld></p:sldLayout>"#))?;
    book.rels(
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
        &[("slideMaster", "../slideMasters/slideMaster1.xml".into())],
    )?;
    for (i, scene) in pages.into_iter().enumerate() {
        let n = i + 1;
        let _ = write!(slides, r#"<p:sldId id="{}" r:id="rId{}"/>"#, i + 256, n + 1);
        rels.push(("slide", format!("slides/slide{n}.xml")));
        let mut page = format!(
            r#"<p:sld {PPT}><p:cSld name="{}">{TREE}"#,
            xml(d
                .slides
                .get(i)
                .map(|p| p.title)
                .unwrap_or("Contexte du relevé"))
        );
        let shapes = scene.0.len() + 2;
        for (j, (c, shape)) in scene.0.into_iter().enumerate() {
            ppt_shape(&mut page, j + 2, c, shape);
        }
        let mut links = vec![("slideLayout", "../slideLayouts/slideLayout1.xml".to_owned())];
        let notes = d.slides.get(i).map_or("", |p| p.notes);
        if !notes.trim().is_empty() {
            links.push(("notesSlide", format!("../notesSlides/notesSlide{n}.xml")));
            book.part(&format!("ppt/notesSlides/notesSlide{n}.xml"), "presentationml.notesSlide", &blocks::notes(notes))?;
            book.rels(
                &format!("ppt/notesSlides/_rels/notesSlide{n}.xml.rels"),
                &[
                    ("notesMaster", "../notesMasters/notesMaster1.xml".into()),
                    ("slide", format!("../slides/slide{n}.xml")),
                ],
            )?;
        }
        for (j, area) in scene.1 {
            drawn += 1;
            links.push(("chart", format!("../charts/chart{drawn}.xml")));
            page.push_str(&charts::frame(shapes + drawn, links.len(), d.widgets[j].title, &area));
            charts::write(&mut book, drawn, &d.widgets[j])?;
        }
        page.push_str("</p:spTree></p:cSld></p:sld>");
        book.part(
            &format!("ppt/slides/slide{n}.xml"),
            "presentationml.slide",
            &page,
        )?;
        book.rels(
            &format!("ppt/slides/_rels/slide{n}.xml.rels"),
            &links,
        )?;
    }
    slides.push_str(r#"</p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#);
    book.part(
        "ppt/presentation.xml",
        "presentationml.presentation.main",
        &slides,
    )?;
    if noted {
        rels.push(("notesMaster", "notesMasters/notesMaster1.xml".into()));
        blocks::notes_master(&mut book)?;
    }
    book.rels("ppt/_rels/presentation.xml.rels", &rels)?;
    book.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Read;

    fn sample() -> Value {
        let item = json!({"id":"a","x":0.1,"y":0,"w":99.9,"h":100});
        json!({
            "title":"Bilan <script>","source":"Jeu fictif","date":"01/01/2026","context":"Postes de test",
            "widgets":[
                {"id":"a","title":"État & santé","section":"Parc","caption":"Synthèse","type":"bar","color":"#007f87","value":33,
                "rows":[{"label":" =1+1","value":10.5},{"label":"Unité","value":20},{"label":"_x000A_","value":2.5}],"limit":1,"raw":false},
                {"id":"b","title":"HORS_SELECTION"}
            ],
            "slides":[{"title":"Première page","items":[item]},{"title":"Autre page","items":[item]}]
        })
    }

    #[test]
    fn rejects_invalid_geometry_ids_colors_and_series() {
        let source = sample();
        assert!(build("unknown", &source).is_err());
        for (path, value) in [
            ("/slides/0/items/0/w", json!(100)),
            ("/slides/0/items/0/h", json!(4.9)),
            ("/slides/0/items/0/y", json!(0.01)),
            ("/slides/0/items/0/id", json!("absent")),
            ("/slides", json!([])),
            ("/slides/0/items/0", json!([])),
            ("/widgets/1/id", json!("a")),
            ("/widgets/0/color", json!("red")),
            ("/widgets/0/type", json!("script")),
            ("/widgets/0/rows/1/value", json!("NaN")),
            ("/widgets/0/limit", json!(21)),
            ("/widgets/0/raw", json!(0)),
            ("/title", json!("a".repeat(81))),
            ("/context", json!("\u{0}")),
        ] {
            let mut d = source.clone();
            *d.pointer_mut(path).unwrap() = value;
            assert!(validate(&d).is_err(), "{path}");
        }
    }

    #[test]
    fn groups_categories_but_keeps_report_and_chronological_order() {
        let rows = [("A", 1.), ("B", 2.), ("C", 4.)];
        for kind in ["ring", "column", "bar"] {
            assert_eq!(
                visible(&rows, kind, 1, false),
                [("A".into(), 1.), ("Autres (2)".into(), 6.)]
            );
            assert_eq!(visible(&rows, kind, 1, true), [("A".into(), 1.)]);
        }
        assert_eq!(
            visible(&rows, "line", 2, false),
            [("B".into(), 2.), ("C".into(), 4.)]
        );
        assert_eq!(visible(&rows, "table", 1, false), [("A".into(), 1.)]);
        let source = sample();
        let d = validate(&source).unwrap();
        assert_eq!(d.widgets.len(), 1);
        assert_eq!(d.widgets[0].pages, [1, 2]);
        assert_eq!(d.widgets[0].rows.len(), 3);
        assert_eq!(d.widgets[0].visible.len(), 2);
    }

    #[test]
    fn a_truncated_slide_announces_the_missing_rows() {
        // À l’écran, Supervision affiche « Synthèse · 1 sur 3 » pour ces quatre widgets.
        for (kind, raw) in [
            ("table", false),
            ("bar", true),
            ("column", true),
            ("line", true),
        ] {
            let mut source = sample();
            source["widgets"][0]["type"] = json!(kind);
            source["widgets"][0]["raw"] = json!(raw);
            let deck = validate(&source).unwrap();
            let texts = scenes(&deck, false, false)[0]
                .0
                .iter()
                .filter_map(|(_, shape)| match shape {
                    Shape::Text { content, .. } => Some(content.to_string()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert!(
                texts.iter().any(|t| t.contains("sur 3")),
                "{kind} brut={raw} · {texts:?}"
            );
            let html = String::from_utf8(build("html", &source).unwrap()).unwrap();
            assert!(html.contains("sur 3"), "{kind} brut={raw}");
        }
    }

    #[test]
    fn ring_keeps_the_indicator_when_only_some_values_are_visible() {
        let mut source = sample();
        let widget = &mut source["widgets"][0];
        widget["type"] = json!("ring");
        widget["raw"] = json!(true);
        widget["value"] = json!(765);
        let deck = validate(&source).unwrap();
        assert_eq!(deck.widgets[0].visible.len(), 1);
        let mut scene = Scene::default();
        scene.ring(&deck.widgets[0], Rect(0., 0., 400., 160.));
        assert!(matches!(
            scene.0.last(),
            Some((_, Shape::Text { content, .. })) if content == "765"
        ));
    }

    #[test]
    fn accessible_ring_gives_each_category_its_color_and_its_shape() {
        let source = |marks: Option<Value>| {
            let mut d = sample();
            let w = &mut d["widgets"][0];
            w["type"] = json!("ring");
            w["limit"] = json!(2);
            if let Some(marks) = marks {
                w["marks"] = marks;
                d["palette"] = json!([
                    {"color":"#112233","points":[[0,0],[100,0],[50,100]]},
                    {"color":"#445566","points":[[0,0],[100,0],[100,100],[0,100]]},
                    {"color":"#778899","points":[[50,0],[100,40],[80,100],[20,100],[0,40]]},
                ]);
            }
            d
        };
        // Contour d’une légende : ni un secteur, long de dizaines de points, ni la forme blanche posée dessus.
        let read = |d: &Value| {
            let deck = validate(d).unwrap();
            let mut scene = Scene::default();
            scene.ring(&deck.widgets[0], Rect(0., 0., 400., 160.));
            let (mut arcs, mut keys, mut inside, mut texts) = (vec![], vec![], 0, vec![]);
            for (c, shape) in &scene.0 {
                match shape {
                    Shape::Polygon(p) if p.len() > 12 => arcs.push(c.to_string()),
                    Shape::Polygon(p) if *c != WHITE => keys.push((c.to_string(), p.len())),
                    Shape::Polygon(_) | Shape::Area(_) => inside += 1,
                    Shape::Box(_) => keys.push((c.to_string(), 4)),
                    Shape::Text { content, .. } => texts.push(content.clone()),
                }
            }
            (arcs, keys, inside, texts)
        };
        let accessible = read(&source(Some(json!([2, 0, 1]))));
        assert_eq!(accessible.0, ["778899", "112233", "445566"]);
        let keys = [("778899", 5), ("112233", 3), ("445566", 4)].map(|(c, n)| (c.to_owned(), n));
        assert_eq!(accessible.1, keys);
        assert_eq!(accessible.2, 3);
        let standard = read(&source(None));
        assert_eq!(standard.0, ["007f87", PALETTE[0], PALETTE[1]]);
        assert_eq!(standard.2, 0);
        // Les mêmes libellés et les mêmes valeurs, quelle que soit la palette.
        assert_eq!(accessible.3, standard.3);
        assert!(standard.3.iter().any(|t| t == "Autres (1)"));
        for format in ["html", "pdf", "pptx", "xlsx", "csv"] {
            build(format, &source(Some(json!([2, 0, 1])))).unwrap();
        }
        for marks in [json!([2, 0]), json!([2, 0, 1, 1]), json!([2, 0, 3]), json!("2")] {
            assert!(validate(&source(Some(marks))).is_err());
        }
        for (path, value) in [
            ("/palette/0/color", json!("red")),
            ("/palette/0/points/0/0", json!(100.1)),
            ("/palette/0/points/0/1", json!(-1)),
            ("/palette/0/points", json!([[0, 0], [1, 1]])),
            ("/palette", json!("distinct")),
        ] {
            let mut d = source(Some(json!([2, 0, 1])));
            *d.pointer_mut(path).unwrap() = value;
            assert!(validate(&d).is_err(), "{path}");
        }
    }

    #[test]
    fn html_and_csv_protect_user_text_and_include_all_selected_data_once() {
        let d = sample();
        let html = String::from_utf8(build("html", &d).unwrap()).unwrap();
        assert!(html.contains("&lt;script&gt;") && html.contains("default-src 'none'"));
        assert!(!html.contains("<script") && !html.contains("HORS_SELECTION"));
        assert_eq!(html.matches("<figure ").count(), 2);
        assert_eq!(html.matches("<td>Unité").count(), 1);
        let csv = String::from_utf8(build("csv", &d).unwrap()).unwrap();
        assert!(csv.starts_with('\u{feff}') && csv.contains("\"' =1+1\";10,5;"));
        assert!(!csv.contains("HORS_SELECTION"));
        assert_eq!(csv.matches(";33;").count(), 1);
        assert_eq!(csv.lines().count(), 4);
    }

    #[test]
    fn pdf_has_resolvable_offsets_and_selectable_winansi_text() {
        let mut source = sample();
        source["widgets"][0]["caption"] = json!("Seuil ≥ 10 · cible ≤ 20 · A → B");
        let b = build("pdf", &source).unwrap();
        assert!(b.starts_with(b"%PDF-1.4"));
        let doc = String::from_utf8_lossy(&b);
        assert!(doc.contains("/Count 2 ") && doc.contains("/MediaBox [0 0 907.086614 510.23622]"));
        assert!(doc.contains(r"Seuil\040>=\04010") && doc.contains(r"cible\040<=\04020") && doc.contains(r"A\040>\040B"));
        assert!(doc.contains(r"\311tat") && !doc.contains("HORS_SELECTION"));
        let index: usize = doc
            .split("startxref\n")
            .nth(1)
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let table = std::str::from_utf8(&b[index..]).unwrap();
        assert!(table.starts_with("xref\n"));
        for (i, line) in table.lines().skip(3).take(8).enumerate() {
            let offset: usize = line[..10].parse().unwrap();
            assert!(b[offset..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
        }
    }

    #[test]
    fn office_parts_are_internal_without_macros_or_formulas() {
        for format in ["xlsx", "pptx"] {
            let mut zip =
                zip::ZipArchive::new(Cursor::new(build(format, &sample()).unwrap())).unwrap();
            let mut contents = BTreeMap::new();
            for i in 0..zip.len() {
                let mut file = zip.by_index(i).unwrap();
                let mut xml = String::new();
                file.read_to_string(&mut xml).unwrap();
                assert!(
                    !xml.contains("External")
                        && !xml.contains("<f>")
                        && !xml.contains("HORS_SELECTION")
                );
                contents.insert(file.name().to_owned(), xml);
            }
            assert!(
                contents.contains_key("[Content_Types].xml")
                    && contents.contains_key("_rels/.rels")
            );
            if format == "xlsx" {
                let sheet = &contents["xl/worksheets/sheet2.xml"];
                assert!(sheet.contains("inlineStr") && sheet.contains("_x005F_x000A_"));
                assert!(sheet.contains("<v>10.5</v>"));
                assert_eq!(sheet.matches("<v>33</v>").count(), 1);
            } else {
                assert!(contents["ppt/slides/slide2.xml"].contains("État &amp; santé"));
                assert!(contents["ppt/slides/slide1.xml"].contains("Autres (2)"));
            }
        }
    }

    fn parts(bytes: Vec<u8>) -> BTreeMap<String, String> {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        (0..zip.len())
            .map(|i| {
                let mut file = zip.by_index(i).unwrap();
                let mut raw = Vec::new();
                file.read_to_end(&mut raw).unwrap();
                (file.name().to_owned(), String::from_utf8_lossy(&raw).into_owned())
            })
            .collect()
    }
    fn placed(kind: &str) -> Value {
        json!({"id":format!("{kind}1"),"kind":kind,"title":"Points <à suivre>","text":"Un seuil franchi\nUne relecture","x":0,"y":0,"w":100,"h":100})
    }
    /// Toutes les cibles citées existent, chaque partie a un type.
    fn linked(all: &BTreeMap<String, String>) {
        let types = &all["[Content_Types].xml"];
        for (path, body) in all.iter().filter(|(p, _)| p.ends_with(".rels")) {
            let base = path.replace("_rels/", "");
            let mut dir: Vec<&str> = base.split('/').collect();
            dir.pop();
            for target in body.split("Target=\"").skip(1).map(|s| s.split('"').next().unwrap()) {
                let mut at = dir.clone();
                for step in target.split('/') {
                    if step == ".." { at.pop(); } else { at.push(step) }
                }
                let full = at.join("/");
                assert!(all.contains_key(&full), "{path} cite {full}");
                assert!(types.contains(&format!("/{full}\"")) || full.ends_with(".xlsx") && types.contains("Extension=\"xlsx\""), "{full}");
            }
        }
    }

    #[test]
    fn les_notes_ne_sortent_que_dans_powerpoint() {
        let mut d = sample();
        d["slides"][0]["notes"] = json!("NOTE & rappel\nSuite");
        d["slides"][1]["items"] = json!([placed("text")]);
        d["warning"] = json!("À vérifier : 1 page sans donnée");
        for format in ["html", "csv", "pdf", "xlsx"] {
            let bytes = build(format, &d).unwrap();
            let all = if format == "xlsx" { parts(bytes).into_values().collect() } else { String::from_utf8_lossy(&bytes).into_owned() };
            assert!(!all.contains("NOTE") && !all.contains("rappel"), "{format}");
        }
        let html = String::from_utf8(build("html", &d).unwrap()).unwrap();
        assert!(html.contains("Points &lt;à suivre&gt;") && html.contains("Une relecture"));
        assert_eq!(html.matches("1 page sans donnée").count(), 1, "première page seulement");
        let all = parts(build("pptx", &d).unwrap());
        linked(&all);
        let notes = &all["ppt/notesSlides/notesSlide1.xml"];
        assert!(notes.contains("NOTE &amp; rappel") && notes.contains("Suite"));
        assert!(!all.contains_key("ppt/notesSlides/notesSlide2.xml"));
        assert!(!all["ppt/slides/slide1.xml"].contains("NOTE"));
        assert!(all["ppt/presentation.xml"].contains("notesMasterIdLst"));
        assert!(!parts(build("pptx", &sample()).unwrap()).contains_key("ppt/notesMasters/notesMaster1.xml"));
    }

    #[test]
    fn graphiques_powerpoint_modifiables_avec_les_memes_valeurs() {
        let mut d = sample();
        d["charts"] = json!(true);
        for (kind, tag, order) in [
            ("bar", "c:barChart", &["<c:tx>", "<c:spPr>", "<c:invertIfNegative", "<c:dLbls>", "<c:cat>", "<c:val>"][..]),
            ("ring", "c:doughnutChart", &["<c:tx>", "<c:dPt>", "<c:dLbls>", "<c:cat>", "<c:val>"][..]),
        ] {
            d["widgets"][0]["type"] = json!(kind);
            let all = parts(build("pptx", &d).unwrap());
            linked(&all);
            let chart = &all["ppt/charts/chart1.xml"];
            assert!(chart.contains(&format!("<{tag}>")) && chart.contains("<c:v>10.5</c:v>"));
            assert!(chart.contains("Autres (2)") && chart.contains("<c:v>22.5</c:v>"));
            assert!(chart.contains("<c:externalData r:id=\"rId1\">"));
            assert_eq!(chart.contains("dLblPos"), kind != "ring", "position interdite sur un anneau");
            let at: Vec<_> = order.iter().map(|t| chart.find(t).unwrap_or_else(|| panic!("{t}"))).collect();
            assert!(at.is_sorted(), "{kind} {at:?}");
            let slide = &all["ppt/slides/slide1.xml"];
            assert_eq!(slide.matches("<p:graphicFrame>").count(), 1);
            assert!(slide.contains("Total 33"));
            // Le classeur joint contient les mêmes nombres.
            let book = {
                let mut zip = zip::ZipArchive::new(Cursor::new(build("pptx", &d).unwrap())).unwrap();
                let mut raw = Vec::new();
                zip.by_name("ppt/embeddings/Classeur1.xlsx").unwrap().read_to_end(&mut raw).unwrap();
                parts(raw)
            };
            linked(&book);
            assert!(book["xl/worksheets/sheet1.xml"].contains("<v>10.5</v>") && book["xl/worksheets/sheet1.xml"].contains("<v>22.5</v>"));
        }
        // Une courbe garde son dessin, et l’export standard n’a aucun graphique joint.
        d["widgets"][0]["type"] = json!("line");
        assert!(!parts(build("pptx", &d).unwrap()).contains_key("ppt/charts/chart1.xml"));
        assert!(!parts(build("pptx", &sample()).unwrap()).contains_key("ppt/charts/chart1.xml"));
    }

    #[test]
    fn une_feuille_excel_par_section() {
        let mut d = sample();
        let widget = d["widgets"][0].clone();
        d["widgets"] = json!((0..4).map(|i| {
            let mut w = widget.clone();
            w["id"] = json!(format!("w{i}"));
            w["section"] = json!(["Parc: état/suivi [1]", "PARC  état suivi  1", "Données", ""][i]);
            w["value"] = json!(100 + i);
            w
        }).collect::<Vec<_>>());
        d["slides"] = json!([{"title":"Page","items":(0..4).map(|i| json!({"id":format!("w{i}"),"x":0,"y":0,"w":50,"h":50})).collect::<Vec<_>>()}]);
        assert_eq!(parts(build("xlsx", &d).unwrap()).keys().filter(|k| k.contains("worksheets/sheet")).count(), 2);
        d["sections"] = json!(true);
        let all = parts(build("xlsx", &d).unwrap());
        linked(&all);
        let names: Vec<_> = all["xl/workbook.xml"].split("<sheet name=\"").skip(1).map(|s| s.split('"').next().unwrap().to_owned()).collect();
        assert_eq!(names, ["Présentation", "Données", "Parc  état suivi  1", "PARC  état suivi  1 (2)", "Données (2)", "Indicateurs"]);
        assert!(all["xl/worksheets/sheet3.xml"].contains("<v>100</v>") && !all["xl/worksheets/sheet3.xml"].contains("<v>101</v>"));
        assert!(all["xl/worksheets/sheet6.xml"].contains("<v>103</v>"));
    }

    #[test]
    fn un_tableau_entier_garde_ses_absences_vides() {
        let mut d = sample();
        d.as_object_mut().unwrap().remove("slides");
        d["widgets"] = json!([
            d["widgets"][0],
            {"id":"c","title":"Relevé absent","section":"Annuaire","caption":"À relire","type":"number","color":"#007f87","value":null,"rows":[]},
            {"id":"d","title":"Petit","section":"Parc","caption":"","type":"number","color":"#007f87","value":null,"masked":true,"rows":[],
             "from":{"date":"02/01/2026 08:00","source":"Annuaire","scope":"Unité"}}
        ]);
        let csv = String::from_utf8(build("boardCsv", &d).unwrap()).unwrap();
        let lines: Vec<_> = csv.lines().collect();
        assert_eq!(lines.len(), 7);
        assert!(lines[0].contains("Bilan <script> · 01/01/2026 · Jeu fictif · Postes de test"));
        assert!(lines[2].contains(";10,5;33;") && lines[3].contains("\"Unité\";20;;"));
        assert!(lines[5].contains("\"Relevé absent\";\"Chiffre clé\";;;;\"À relire\";\"01/01/2026\""), "{}", lines[5]);
        assert!(lines[6].contains(";< 5;;") && lines[6].ends_with("\"02/01/2026 08:00\";\"Annuaire\";\"Unité\""), "{}", lines[6]);
        let html = String::from_utf8(build("boardHtml", &d).unwrap()).unwrap();
        for absent in ["<script", "<a ", "<button", "http:", "https:", "onclick"] {
            assert!(!html.contains(absent), "{absent}");
        }
        assert!(html.contains("N/D") && html.contains("&lt; 5") && html.contains("01/01/2026 · Jeu fictif"));
        assert_eq!(html.matches("<h2>").count(), 2);
        // Une valeur masquée qui voyagerait avec son nombre est refusée.
        d["widgets"][2]["value"] = json!(3);
        assert!(build("boardCsv", &d).is_err());
    }

    #[test]
    fn un_texte_trop_long_dit_qu_il_est_coupe() {
        let mut d = sample();
        let mut item = placed("text");
        item["h"] = json!(20);
        item["w"] = json!(20);
        item["text"] = json!("ligne assez longue pour deborder\n".repeat(20));
        d["slides"] = json!([{"title":"Page","items":[item]}]);
        let html = String::from_utf8(build("html", &d).unwrap()).unwrap();
        assert!(html.contains("… suite non affichée"));
        d["slides"][0]["items"][0]["kind"] = json!("frame");
        assert!(build("html", &d).is_err());
        // Une carte demandée sans tracé n’est pas remplacée par une page blanche.
        d["slides"][0]["items"][0]["kind"] = json!("map");
        assert!(build("html", &d).is_err());
    }
}

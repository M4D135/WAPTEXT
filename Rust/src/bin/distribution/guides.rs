//! Guides du dépôt convertis en pages HTML pour le dossier Aide : ni script, ni image, ni réseau.
//! Un lien vers un autre guide reste un lien, une adresse Internet s’écrit en clair et un document
//! qui n’est pas livré devient un simple texte. Une ancre absente arrête la fabrication.
use std::{collections::BTreeSet, fs, path::Path};
use waptext::aide::{file, stamp, CONTENTS, DATE, GUIDES, VERSION};

type Res<T> = Result<T, String>;
const HEAD: &str = r#"<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<style>
:root{color-scheme:light dark;--back:#fff;--ink:#1c2530;--line:#cfd6de;--link:#0a58ca;--code:#f1f4f7}
@media (prefers-color-scheme:dark){:root{--back:#14191f;--ink:#e6ebf0;--line:#3a444f;--link:#8ab8ff;--code:#1f262e}}
body{font:16px/1.6 "Segoe UI",system-ui,sans-serif;background:var(--back);color:var(--ink);margin:0;padding:20px}
header,main,footer{max-width:54rem;margin:0 auto}
header,footer{font-size:.9rem}footer{margin-top:3rem;padding-top:1rem;border-top:1px solid var(--line)}
h1,h2,h3,h4{line-height:1.25;margin:2rem 0 .6rem}h1{margin-top:1rem}
a{color:var(--link)}li{margin:.25rem 0}
code{background:var(--code);padding:.1em .3em;border-radius:.25em;overflow-wrap:anywhere}
pre{background:var(--code);padding:1rem;overflow:auto}pre code{padding:0;overflow-wrap:normal}
.table{overflow-x:auto}table{border-collapse:collapse;width:100%}
th,td{border:1px solid var(--line);padding:.45rem .6rem;text-align:left;vertical-align:top}
blockquote{border-left:3px solid var(--line);margin:0;padding:.1rem 1rem}
.toc{border:1px solid var(--line);border-radius:6px;padding:.6rem 1rem;margin:1rem 0 2rem}.toc ul{columns:2 18rem;margin:.3rem 0;padding-left:1.2rem}
@media print{header,.toc{display:none}a{color:inherit;text-decoration:none}}
</style>
"#;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// Texte d’un fragment déjà rendu, sans ses balises.
fn bare(html: &str) -> String {
    let (mut out, mut tag) = (String::new(), false);
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}
/// Même ancre que GitHub, tiret final compris : les liens des guides en dépendent.
fn slug(title: &str) -> String {
    let keep = |c: &char| c.is_alphanumeric() || matches!(c, '_' | '-' | ' ');
    title.to_lowercase().chars().filter(keep).map(|c| if c == ' ' { '-' } else { c }).collect()
}
fn shell(title: &str, body: &str, contents: bool) -> String {
    let back = if contents { "" } else { "<header><a href=\"index.html\">Tous les guides</a></header>\n" };
    format!(
        "<!DOCTYPE html>\n<html lang=\"fr\">\n<head>\n{HEAD}{}\n<title>{} · WAPTEXT</title>\n</head>\n<body>\n{back}<main>\n{body}</main>\n<footer>WAPTEXT {VERSION} · guides du {DATE}</footer>\n</body>\n</html>\n",
        stamp(),
        escape(title)
    )
}

struct Item {
    level: usize,
    number: Option<String>,
    text: String,
}
fn item(line: &str) -> Option<Item> {
    let text = line.trim_start();
    let level = (line.len() - text.len()) / 2;
    let made = |number, text: &str| Some(Item { level, number, text: text.trim().into() });
    if let Some(rest) = ["- ", "* ", "+ ", "• "].iter().find_map(|m| text.strip_prefix(m)) {
        return made(None, rest);
    }
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let rest = text[digits..].strip_prefix(". ").or(text[digits..].strip_prefix(") "))?;
    (1..=3).contains(&digits).then(|| made(Some(text[..digits].into()), rest)).flatten()
}
/// Titre Markdown, ou ligne en capitales d’un fichier texte.
fn heading(line: &str, plain: bool) -> Option<(usize, &str)> {
    let text = line.trim();
    if plain {
        let title = text.chars().filter(|c| c.is_alphabetic()).count() >= 3
            && !text.contains(char::is_lowercase)
            && !text.ends_with('.')
            && item(line).is_none();
        return title.then_some((2, text));
    }
    let level = line.bytes().take_while(|b| *b == b'#').count();
    ((1..=4).contains(&level) && line[level..].starts_with(' ')).then(|| (level, line[level..].trim()))
}
fn fence(line: &str) -> Option<&str> {
    ["```", "~~~"].into_iter().find(|m| line.trim_start().starts_with(m))
}
fn cells(line: &str) -> Vec<String> {
    let line = line.trim().replace("\\|", "\u{1}");
    let line = line.strip_prefix('|').unwrap_or(&line);
    line.strip_suffix('|').unwrap_or(line).split('|').map(|c| c.trim().replace('\u{1}', "|")).collect()
}
fn rule(line: &str) -> bool {
    line.contains('|') && cells(line).iter().all(|c| c.contains('-') && c.chars().all(|c| matches!(c, '-' | ':')))
}

struct Page<'a> {
    source: &'a str,
    plain: bool,
    ids: BTreeSet<String>,
    /// Guide et ancre demandés par chaque lien interne.
    links: Vec<(String, String)>,
}
impl Page<'_> {
    fn inline(&mut self, text: &str) -> String {
        if self.plain {
            return escape(text);
        }
        let (mut out, mut rest, mut word) = (String::new(), text, false);
        'text: while let Some(c) = rest.chars().next() {
            let after = &rest[c.len_utf8()..];
            if c == '\\' && after.starts_with(|c: char| c.is_ascii_punctuation()) {
                out += &escape(&after[..1]);
                rest = &after[1..];
                continue;
            }
            if let Some(end) = after.find('`').filter(|_| c == '`') {
                out += &format!("<code>{}</code>", escape(&after[..end]));
                rest = &after[end + 1..];
                continue;
            }
            for (mark, tag) in [("**", "strong"), ("*", "em"), ("_", "em")] {
                let Some(body) = rest.strip_prefix(mark).filter(|b| !b.starts_with(' ') && !(word && mark == "_")) else {
                    continue;
                };
                if let Some(end) = body.find(mark).filter(|&e| e > 0 && !body[..e].ends_with(' ')) {
                    let inner = self.inline(&body[..end]);
                    out += &format!("<{tag}>{inner}</{tag}>");
                    rest = &body[end + mark.len()..];
                    word = false;
                    continue 'text;
                }
            }
            if let Some((label, target, next)) = link(rest) {
                let label = self.inline(label);
                out += &self.anchor(label, target);
                rest = next;
                continue;
            }
            out += &escape(&rest[..c.len_utf8()]);
            word = c.is_alphanumeric();
            rest = after;
        }
        out
    }
    fn anchor(&mut self, label: String, target: &str) -> String {
        if target.starts_with("https://") || target.starts_with("http://") {
            return format!("{label} ({})", escape(target));
        }
        let (path, id) = target.split_once('#').unwrap_or((target, ""));
        // Résolution relative normalisée : « ./ », « ../ » et formes absolues
        // désignent le même guide. À défaut, seul un nom de fichier égal à
        // celui d’un guide livré sert ; tout le reste reste un texte.
        let full = if path.is_empty() {
            self.source.to_owned()
        } else {
            let base = self.source.rsplit_once('/').map(|(folder, _)| folder).unwrap_or("");
            let mut parts: Vec<&str> = if path.starts_with('/') || base.is_empty() {
                Vec::new()
            } else {
                base.split('/').collect()
            };
            for part in path.trim_start_matches('/').split('/') {
                match part {
                    "" | "." => {}
                    ".." => {
                        parts.pop();
                    }
                    part => parts.push(part),
                }
            }
            parts.join("/")
        };
        let name = path.rsplit('/').next().unwrap_or("");
        let Some(guide) = GUIDES
            .iter()
            .find(|g| g.source == full)
            .or_else(|| GUIDES.iter().find(|g| g.source.rsplit('/').next() == Some(name)))
        else {
            return label;
        };
        self.links.push((guide.id.into(), id.into()));
        let name = if path.is_empty() { String::new() } else { format!("{}.html", guide.id) };
        let hash = if id.is_empty() { String::new() } else { format!("#{}", escape(id)) };
        format!("<a href=\"{name}{hash}\">{label}</a>")
    }
    fn list(&mut self, items: &[Item], out: &mut String) {
        let mut i = 0;
        while i < items.len() {
            let (level, first) = (items[i].level, &items[i].number);
            let tag = if first.is_some() { "ol" } else { "ul" };
            // Une liste coupée par un paragraphe reprend à son numéro.
            let start = first.as_ref().filter(|n| *n != "1").map(|n| format!(" start=\"{n}\"")).unwrap_or_default();
            *out += &format!("<{tag}{start}>\n");
            while i < items.len() && items[i].level == level && items[i].number.is_some() == (tag == "ol") {
                let end = items[i + 1..].iter().position(|n| n.level <= level).map_or(items.len(), |n| i + 1 + n);
                *out += &format!("<li>{}", self.inline(&items[i].text));
                self.list(&items[i + 1..end], out);
                *out += "</li>\n";
                i = end;
            }
            *out += &format!("</{tag}>\n");
        }
    }
    fn id(&mut self, title: &str) -> String {
        let base = slug(title);
        let mut id = base.clone();
        for n in 1.. {
            if self.ids.insert(id.clone()) {
                break;
            }
            id = format!("{base}-{n}");
        }
        id
    }
    fn body(&mut self, text: &str, title: &str) -> Res<String> {
        let lines: Vec<&str> = text.lines().collect();
        let source = self.source;
        let bad = |i: usize, why: &str| Err(format!("{source} : ligne {} : {why}", i + 1));
        // Ce qui interrompt un paragraphe sans ligne vide.
        let plain = self.plain;
        let opens = |i: usize| {
            let line = lines[i];
            heading(line, plain).is_some()
                || item(line).is_some()
                || !plain
                    && (fence(line).is_some()
                        || line.starts_with('>')
                        || line.contains('|') && lines.get(i + 1).is_some_and(|l| rule(l)))
        };
        let (mut out, mut toc, mut i) = (String::new(), String::new(), 0);
        if plain {
            out = format!("<h1>{}</h1>\n", escape(title));
        }
        let mut top = out.len();
        while i < lines.len() {
            let line = lines[i];
            if line.trim().is_empty() {
                i += 1;
            } else if let Some(mark) = fence(line).filter(|_| !plain) {
                let Some(n) = lines[i + 1..].iter().position(|l| l.trim() == mark) else {
                    return bad(i, "bloc de code non fermé.");
                };
                out += &format!("<pre><code>{}</code></pre>\n", escape(&lines[i + 1..i + 1 + n].join("\n")));
                i += n + 2;
            } else if let Some((level, raw)) = heading(line, plain) {
                let html = self.inline(raw);
                let id = self.id(&bare(&html));
                out += &format!("<h{level} id=\"{}\">{html}</h{level}>\n", escape(&id));
                if level == 1 {
                    top = out.len();
                } else if level == 2 {
                    toc += &format!("<li><a href=\"#{}\">{}</a></li>\n", escape(&id), escape(&bare(&html)));
                }
                i += 1;
            } else if !plain && line.len() > 2 && line.chars().all(|c| c == '-') {
                out += "<hr>\n";
                i += 1;
            } else if !plain && line.contains('|') && lines.get(i + 1).is_some_and(|l| rule(l)) {
                let width = cells(line).len();
                out += "<div class=\"table\"><table>\n";
                let first = i;
                while i < lines.len() && lines[i].contains('|') {
                    let row = cells(lines[i]);
                    if row.len() != width {
                        return bad(i, "tableau avec un nombre de colonnes différent.");
                    }
                    let tag = if i == first { "th" } else { "td" };
                    if i != first + 1 {
                        out += "<tr>";
                        for cell in &row {
                            out += &format!("<{tag}>{}</{tag}>", self.inline(cell));
                        }
                        out += "</tr>\n";
                    }
                    i += 1;
                }
                out += "</table></div>\n";
            } else if !plain && line.starts_with('>') {
                let from = i;
                while i < lines.len() && lines[i].starts_with('>') {
                    i += 1;
                }
                let quote: Vec<_> = lines[from..i].iter().map(|l| l[1..].trim()).collect();
                out += &format!("<blockquote><p>{}</p></blockquote>\n", self.inline(&quote.join(" ")));
            } else if let Some(first) = item(line) {
                let mut items = vec![first];
                i += 1;
                while i < lines.len() && !lines[i].trim().is_empty() {
                    match item(lines[i]) {
                        Some(next) => items.push(next),
                        // Une ligne en retrait continue le point précédent.
                        None if lines[i].starts_with("  ") && fence(lines[i]).is_none() => {
                            let last = items.last_mut().expect("Liste vide");
                            last.text += " ";
                            last.text += lines[i].trim();
                        }
                        None => break,
                    }
                    i += 1;
                }
                self.list(&items, &mut out);
            } else {
                let from = i;
                i += 1;
                while i < lines.len() && !lines[i].trim().is_empty() && !opens(i) {
                    i += 1;
                }
                let text: Vec<_> = lines[from..i].iter().map(|l| l.trim()).collect();
                out += &format!("<p>{}</p>\n", self.inline(&text.join(" ")));
            }
        }
        if toc.matches("<li>").count() >= 3 {
            out.insert_str(top, &format!("<nav class=\"toc\" aria-label=\"Dans ce guide\"><strong>Dans ce guide</strong><ul>\n{toc}</ul></nav>\n"));
        }
        Ok(out)
    }
}
/// Libellé, cible et suite d’un lien Markdown placé au début du texte.
fn link(text: &str) -> Option<(&str, &str, &str)> {
    let (label, rest) = text.strip_prefix('[')?.split_once(']')?;
    let (target, next) = rest.strip_prefix('(')?.split_once(')')?;
    Some((label, target, next))
}
fn render<'a>(source: &'a str, title: &str, text: &str) -> Res<(Page<'a>, String)> {
    let mut page = Page { source, plain: source.ends_with(".txt"), ids: BTreeSet::new(), links: vec![] };
    let body = page.body(text.strip_prefix('\u{feff}').unwrap_or(text), title)?;
    Ok((page, body))
}
/// Pages du dossier Aide, dans l’ordre de la liste, avec leur chemin dans le ZIP.
pub fn build(root: &Path) -> Res<Vec<(String, String)>> {
    let mut made = Vec::new();
    for g in GUIDES {
        let text = fs::read_to_string(root.join(g.source)).map_err(|_| format!("Guide illisible · {}", g.source))?;
        made.push((g, render(g.source, g.title, &text)?));
    }
    for (_, (page, _)) in &made {
        for (id, hash) in &page.links {
            let target = made.iter().find(|(g, _)| g.id == id).map(|(_, (p, _))| p);
            if !hash.is_empty() && !target.is_some_and(|p| p.ids.contains(hash)) {
                return Err(format!("{} : titre introuvable · {id}#{hash}", page.source));
            }
        }
    }
    let (mut list, mut group) = (String::from("<h1>Aide de WAPTEXT</h1>\n<p>Ces guides se lisent sans Internet.</p>\n"), "");
    for g in GUIDES {
        if g.group != group {
            list += if group.is_empty() { "" } else { "</ul>\n" };
            group = g.group;
            list += &format!("<h2>{}</h2>\n<ul>\n", escape(group));
        }
        list += &format!("<li><a href=\"{}.html\">{}</a><br>{}</li>\n", g.id, escape(g.title), escape(g.about));
    }
    list += "</ul>\n";
    let mut out = vec![(file(CONTENTS), shell("Aide", &list, true))];
    out.extend(made.into_iter().map(|(g, (_, body))| (file(g.id), shell(g.title, &body, false))));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn html(text: &str) -> String {
        render("docs/POSTES.md", "Postes", text).unwrap().1
    }

    #[test]
    fn texte_liens_et_code() {
        assert_eq!(html("a < b & **c** `x<y>` \\*d\\* _e_ un_nom_long"), "<p>a &lt; b &amp; <strong>c</strong> <code>x&lt;y&gt;</code> *d* <em>e</em> un_nom_long</p>\n");
        // Un guide livré garde son lien, un document du dépôt devient un texte, une adresse se lit.
        for (link, expected) in [
            ("[Carte](CARTE.md#vue)", "<a href=\"CARTE.html#vue\">Carte</a>"),
            ("[Guide](../GUIDE.txt)", "<a href=\"GUIDE.html\">Guide</a>"),
            ("[Ici](#le-tableau)", "<a href=\"#le-tableau\">Ici</a>"),
            ("[Reprise](REPRISE.md)", "Reprise"),
            ("[Code](../Rust/src/lib.rs)", "Code"),
            ("[`absent`] puis [Carte](CARTE.md)", "[<code>absent</code>] puis <a href=\"CARTE.html\">Carte</a>"),
            ("[**Site**](https://example.invalid/a)", "<strong>Site</strong> (https://example.invalid/a)"),
            ("[Script](javascript:alert)", "Script"),
            ("<script>alert(1)</script>", "&lt;script&gt;alert(1)&lt;/script&gt;"),
        ] {
            assert_eq!(html(link), format!("<p>{expected}</p>\n"), "{link}");
        }
    }

    #[test]
    fn blocs_listes_et_tableaux() {
        assert_eq!(html("- a\n  suite\n  1. b\n  2. c\n- d\n\n3. e"), "<ul>\n<li>a suite<ol>\n<li>b</li>\n<li>c</li>\n</ol>\n</li>\n<li>d</li>\n</ul>\n<ol start=\"3\">\n<li>e</li>\n</ol>\n");
        assert_eq!(html("| A | B |\n| --- | :-: |\n| `x\\|y` | 2 |"), "<div class=\"table\"><table>\n<tr><th>A</th><th>B</th></tr>\n<tr><td><code>x|y</code></td><td>2</td></tr>\n</table></div>\n");
        assert_eq!(html("~~~sh\n# rien\n~~~"), "<pre><code># rien</code></pre>\n");
        for bad in ["```\nsans fin", "| A | B |\n| - | - |\n| 1 |"] {
            assert!(render("docs/POSTES.md", "", bad).is_err(), "{bad}");
        }
        let text = render("GUIDE.txt", "Guide", "INTRODUCTION\nUne *ligne*\n• point").unwrap().1;
        assert_eq!(text, "<h1>Guide</h1>\n<h2 id=\"introduction\">INTRODUCTION</h2>\n<p>Une *ligne*</p>\n<ul>\n<li>point</li>\n</ul>\n");
    }

    #[test]
    fn ancres_de_github_et_sommaire_apres_le_titre() {
        let page = html("# Postes\n\n## Où ? L’état\n## Bis\n## Bis\n");
        assert!(page.starts_with("<h1 id=\"postes\">Postes</h1>\n<nav class=\"toc\""), "{page}");
        for id in ["où--létat", "bis", "bis-1"] {
            assert!(page.contains(&format!("<h2 id=\"{id}\">")) && page.contains(&format!("href=\"#{id}\"")), "{id}");
        }
        assert!(!html("# Un\n## Deux").contains("toc"));
    }

    /// Les vrais guides : aucun lien cassé, aucun script, aucune ressource, la version au pied.
    #[test]
    fn guides_du_depot() {
        let pages = build(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).unwrap();
        assert_eq!(pages.iter().map(|p| p.0.clone()).collect::<Vec<_>>(), waptext::aide::files());
        for (name, html) in &pages {
            for no in ["<script", "<img", "<iframe", "src=", "href=\"http", "javascript:", "\r"] {
                assert!(!html.contains(no), "{no} dans {name}");
            }
            assert_eq!(html.matches("<h1").count(), 1, "{name}");
            assert!(html.contains(&stamp()) && html.contains(&format!("WAPTEXT {VERSION} · guides du {DATE}")), "{name}");
        }
        let links: usize = pages.iter().map(|p| p.1.matches("<a href=").count()).sum();
        assert!(links > 300, "{links} liens");
    }
}

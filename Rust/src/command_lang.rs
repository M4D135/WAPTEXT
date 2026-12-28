//! Analyse syntaxique uniquement. Le registre de la console est responsable
//! de l'autorisation de chaque appel avant toute exécution. Aucun accès
//! au système, au réseau ou à l'environnement depuis ce module.
use std::collections::BTreeMap;

const MAX_INPUT: usize = 8192;
const MAX_STATEMENTS: usize = 32;
const MAX_ARGS: usize = 16;
const MAX_NAME: usize = 64;
const MAX_VALUE: usize = 1024;
const MAX_OUTPUT: usize = 16384;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub name: String,
    pub args: Vec<String>,
}

struct Parser<'a> {
    source: &'a str,
    pos: usize,
    vars: BTreeMap<String, String>,
    output: usize,
}

/// Une commande classique isolée ou une série de déclarations et d'appels.
/// Les variables sont strictement locales à cette saisie. Aucune instruction
/// partielle n'est renvoyée si la suite du programme est incorrecte.
pub fn parse(line: &str) -> Result<Vec<Call>, String> {
    let source = line.strip_prefix('\u{feff}').unwrap_or(line);
    if source.len() > MAX_INPUT {
        return Err("Saisie trop longue. Maximum 8 192 octets.".into());
    }
    let mut p = Parser {
        source,
        pos: 0,
        vars: BTreeMap::new(),
        output: 0,
    };
    for (pos, c) in source.char_indices() {
        if c == '\u{feff}' {
            p.pos = pos;
            return p.fail("La marque BOM est autorisée une seule fois en début de saisie.");
        }
        if (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
            || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{200b}'..='\u{200f}')
        {
            p.pos = pos;
            return p.fail("Caractère de contrôle interdit.");
        }
    }
    p.program()
}

impl Parser<'_> {
    fn fail<T>(&self, message: &str) -> Result<T, String> {
        let before = &self.source[..self.pos];
        let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
        let col = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
        Err(format!("Ligne {line}, colonne {col}. {message}"))
    }
    fn peek(&self) -> Option<char> {
        self.source[self.pos..].chars().next()
    }
    fn take(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += c.len_utf8();
            true
        } else {
            false
        }
    }
    fn spaces(&mut self) -> bool {
        let start = self.pos;
        loop {
            while matches!(self.peek(), Some(' ' | '\r' | '\n' | '\t')) {
                self.pos += 1
            }
            if !self.source[self.pos..].starts_with("//") {
                break;
            }
            self.pos += self.source[self.pos..]
                .find(['\r', '\n'])
                .unwrap_or(self.source.len() - self.pos);
        }
        self.pos != start
    }
    fn identifier(&mut self, dotted: bool) -> Result<String, String> {
        let start = self.pos;
        loop {
            if !matches!(self.peek(), Some('a'..='z' | 'A'..='Z' | '_')) {
                return self.fail(if dotted {
                    "Nom de commande attendu."
                } else {
                    "Nom de variable attendu."
                });
            }
            while self
                .peek()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                self.pos += 1
            }
            if self.pos - start > MAX_NAME {
                return self.fail("Identifiant trop long. Maximum 64 caractères.");
            }
            if !dotted || !self.take('.') {
                break;
            }
        }
        Ok(self.source[start..self.pos].into())
    }
    fn quoted(&mut self, quote: char) -> Result<String, String> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            if self.take(quote) {
                return Ok(out);
            }
            if self.take('\\') {
                match self.peek(){
                    Some(ch @ ('\\'|'\''|'"'))=>{out.push(ch);self.pos+=1;}
                    _=>return self.fail("Échappement invalide. Seuls les guillemets et la barre oblique inverse peuvent être échappés."),
                }
            } else {
                match self.peek() {
                    None => return self.fail("Guillemet fermant manquant."),
                    Some('\r' | '\n' | '\t') => {
                        return self.fail("Une chaîne doit tenir sur une ligne sans tabulation.")
                    }
                    Some(ch) => {
                        out.push(ch);
                        self.pos += ch.len_utf8();
                    }
                }
            }
            if out.len() > MAX_VALUE {
                return self.fail("Chaîne trop longue. Maximum 1 024 octets.");
            }
        }
    }
    fn digits(&mut self) -> Result<(), String> {
        let start = self.pos;
        while matches!(self.peek(), Some('0'..='9')) {
            self.pos += 1;
        }
        if start == self.pos {
            return self.fail("Chiffre attendu dans le nombre.");
        }
        Ok(())
    }
    fn value(&mut self, mode: Mode) -> Result<String, String> {
        if let Some(q @ ('"' | '\'')) = self.peek() {
            return self.quoted(q);
        }
        let start = self.pos;
        if mode == Mode::Classic {
            while let Some(c) = self.peek() {
                if !(c.is_alphanumeric() || matches!(c, '_' | '.' | '-' | '@' | '*' | '?')) {
                    break;
                }
                self.pos += c.len_utf8();
            }
            if self.pos == start {
                return self
                    .fail("Argument attendu. Entourez les valeurs complexes de guillemets.");
            }
        } else if matches!(self.peek(), Some('-' | '+' | '0'..='9')) {
            if !self.take('-') {
                self.take('+');
            }
            self.digits()?;
            if self.take('.') {
                self.digits()?;
            }
        } else if mode == Mode::Call && matches!(self.peek(), Some('a'..='z' | 'A'..='Z' | '_')) {
            let id = self.identifier(false)?;
            let Some(v) = self.vars.get(&id) else {
                return self.fail(
                    "Variable inconnue. Déclarez-la avec let ou placez le texte entre guillemets.",
                );
            };
            return Ok(v.clone());
        } else {
            return self.fail("Valeur attendue. Utilisez un nombre ou du texte entre guillemets.");
        }
        if self.pos - start > MAX_VALUE {
            return self.fail("Valeur trop longue. Maximum 1 024 octets.");
        }
        Ok(self.source[start..self.pos].into())
    }
    fn declaration(&mut self) -> Result<(), String> {
        let key = self.identifier(false)?;
        if key == "let" {
            return self.fail("Le mot let est réservé.");
        }
        if self.vars.contains_key(&key) {
            return self.fail("Variable déjà déclarée dans cette saisie.");
        }
        self.spaces();
        if !self.take('=') {
            return self.fail("Signe égal attendu après le nom de la variable.");
        }
        self.spaces();
        let value = self.value(Mode::Declaration)?;
        self.vars.insert(key, value);
        Ok(())
    }
    fn arguments(&mut self, classic: bool) -> Result<Vec<String>, String> {
        let mut args = Vec::new();
        self.spaces();
        if !classic && self.take(')') {
            return Ok(args);
        }
        loop {
            if classic && matches!(self.peek(), None | Some(';')) {
                break;
            }
            if args.len() >= MAX_ARGS {
                return self.fail("Trop d’arguments. Maximum 16 par appel.");
            }
            let v = self.value(if classic { Mode::Classic } else { Mode::Call })?;
            self.output += v.len();
            if self.output > MAX_OUTPUT {
                return self.fail("Les arguments développés dépassent 16 384 octets.");
            }
            args.push(v);
            let separated = self.spaces();
            if classic {
                if !separated && !matches!(self.peek(), None | Some(';')) {
                    return self
                        .fail("Séparez les arguments par des espaces ou utilisez des guillemets.");
                }
            } else {
                if self.take(')') {
                    break;
                }
                if !self.take(',') {
                    return self.fail("Virgule ou parenthèse fermante attendue.");
                }
                self.spaces();
                if self.peek() == Some(')') {
                    return self.fail("Argument manquant après la virgule.");
                }
            }
        }
        Ok(args)
    }
    fn program(mut self) -> Result<Vec<Call>, String> {
        let mut calls = Vec::new();
        let mut statements = 0;
        self.spaces();
        while self.peek().is_some() {
            statements += 1;
            if statements > MAX_STATEMENTS {
                return self.fail("Saisie limitée à 32 instructions, déclarations comprises.");
            }
            let name = self.identifier(true)?;
            let separated = self.spaces();
            let classic;
            if name == "let" {
                self.declaration()?;
                classic = false;
            } else {
                classic = !self.take('(');
                if classic
                    && (statements != 1 || (!separated && !matches!(self.peek(), None | Some(';'))))
                {
                    return self.fail("Parenthèse ouvrante attendue. Utilisez la forme appel(...) pour enchaîner des instructions.");
                }
                let args = self.arguments(classic)?;
                calls.push(Call { name, args });
            }
            self.spaces();
            if self.peek().is_none() {
                break;
            }
            if !self.take(';') {
                return self.fail("Point-virgule attendu entre deux instructions.");
            }
            self.spaces();
            if classic && self.peek().is_some() {
                return self.fail("La commande classique doit être seule. Utilisez la forme appel(...) pour chaque commande.");
            }
        }
        if calls.is_empty() {
            return self.fail("Saisissez au moins une commande.");
        }
        Ok(calls)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Classic,
    Call,
    Declaration,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn call(name: &str, args: &[&str]) -> Call {
        Call {
            name: name.into(),
            args: args.iter().map(|s| s.to_string()).collect(),
        }
    }
    #[test]
    fn commentaires_hors_des_chaines() {
        assert_eq!(
            parse("// Début\nhelp('a//b'); // fin\nversion()").unwrap(),
            vec![call("help", &["a//b"]), call("version", &[])]
        );
        assert!(parse("// masqué\nhelp();\n// note\nopen(bad)")
            .unwrap_err()
            .starts_with("Ligne 4,"));
    }
    #[test]
    fn classique_et_noms_pointes() {
        for (src, name, args) in [
            ("help", "help", vec![]),
            (" help open ", "help", vec!["open"]),
            ("open Postes", "open", vec!["Postes"]),
            ("postes.count", "postes.count", vec![]),
            ("hosts.find PC-NORD*", "hosts.find", vec!["PC-NORD*"]),
            (
                "hosts.filter \"État WAPT\" 'À contrôler';",
                "hosts.filter",
                vec!["État WAPT", "À contrôler"],
            ),
            ("  commands ( ) ; ", "commands", vec![]),
        ] {
            assert_eq!(parse(src).unwrap(), vec![call(name, &args)])
        }
    }
    #[test]
    fn suite_et_variables_strictement_locales() {
        let src="\u{FEFF} let page = \"Postes\";\nlet n=024;\n help(\"open\");open(page); report(n); hosts.filter('statut', -3.50, +10);";
        assert_eq!(
            parse(src).unwrap(),
            vec![
                call("help", &["open"]),
                call("open", &["Postes"]),
                call("report", &["024"]),
                call("hosts.filter", &["statut", "-3.50", "+10"])
            ]
        );
        assert!(parse("open(page)").is_err());
        assert_eq!(parse("open page").unwrap(), vec![call("open", &["page"])]);
        assert!(parse("let page = 'A'; let page = 'B'; open(page)").is_err());
        assert!(parse("let page = 'A';").is_err());
    }
    #[test]
    fn chaines_inertes_et_delimiteurs() {
        assert_eq!(
            parse(r#"help("un ; deux, \"trois\""); open('PC\\B'); list.convert("a|b")"#).unwrap(),
            vec![
                call("help", &["un ; deux, \"trois\""]),
                call("open", &["PC\\B"]),
                call("list.convert", &["a|b"])
            ]
        );
        assert_eq!(
            parse("hosts.find(\"AUJOURD'HUI\")").unwrap(),
            vec![call("hosts.find", &["AUJOURD'HUI"])]
        );
        assert_eq!(
            parse("let valeur=''; hosts.find(valeur)").unwrap(),
            vec![call("hosts.find", &[""])]
        );
    }
    #[test]
    fn erreurs_sans_echo_ni_retour_partiel() {
        for src in [
            "",
            "  \n ",
            "()",
            ";help()",
            "help();;open()",
            "help open; open('Postes')",
            "help(); open Postes",
            "let a='texte'; open a",
            "let a=help(); help()",
            "let a=b; help()",
            "let 2x=12;help()",
            "let let='x';help()",
            ".help",
            "hosts..find",
            "hosts.2",
            "help('/tmp') open()",
            "open('x',)",
            "report(23e4)",
            "report(0x10)",
            "report(2.)",
            "report(+)",
            "open(\"ligne\nsuivante\")",
            r#"open("\q")"#,
            "open(x)",
            "help(open())",
            "open('A' 'B')",
            "open 'a''b'",
            "open(Postes)",
            "open('fin'",
            "help(",
            "open > fichier",
            "open $(x)",
            "help && open",
            "hosts.find PC|help",
            "open $USER",
            "help /?",
            "help() || open()",
            "help\u{feff}",
            "\u{feff}\u{feff}help",
            "open \"a\u{0000}b\"",
            "help \u{202e}",
            "help\u{200b}",
        ] {
            assert!(parse(src).is_err(), "entrée non rejetée {src:?}")
        }
        for src in [
            "help();\nopen(CONFIDENTIEL)",
            "help();\nopen('CONFIDENTIEL)",
            "help();\nopen('CONFIDENTIEL',)",
        ] {
            let error = parse(src).unwrap_err();
            assert!(error.starts_with("Ligne 2, colonne "));
            assert!(!error.contains("CONFIDENTIEL"));
        }
    }
    #[test]
    fn limites_et_amplification_par_variables() {
        assert!(parse(&"help();".repeat(32)).is_ok());
        assert!(parse(&"help();".repeat(33)).is_err());
        assert!(parse(&format!("open('{}')", "a".repeat(MAX_VALUE))).is_ok());
        assert!(parse(&format!("open('{}')", "é".repeat(MAX_VALUE / 2 + 1))).is_err());
        assert!(parse(&format!("help{}", " ".repeat(MAX_INPUT))).is_err());
        assert!(parse(&"h".repeat(MAX_NAME + 1)).is_err());
        assert!(parse(&format!("help({}1)", "1,".repeat(MAX_ARGS))).is_err());
        let src = format!(
            "let x='{}';{}",
            "a".repeat(MAX_VALUE),
            "open(x);".repeat(MAX_OUTPUT / MAX_VALUE)
        );
        assert!(parse(&src).is_ok());
        assert!(parse(&(src + "open(x);")).is_err());
    }
}

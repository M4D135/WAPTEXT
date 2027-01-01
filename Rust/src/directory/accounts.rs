//! Carnet HKCU v1. Une affectation référence un profil, quel que soit le
//! nombre d’usages. Les affectations ne conservent que les données protégées
//! du profil. Le déchiffrement est limité à la durée de l’opération.
use super::*;
const INVALID: &str = "Comptes locaux illisibles. Aucun enregistrement modifié.";
const MISSING: &str = "Compte introuvable. Actualisez la fenêtre.";
const BAD: &str = "Saisissez un identifiant et un mot de passe.";
const STALE_BOOK: &str = "Les comptes ont changé depuis l’aperçu. Aucun profil supprimé. Recommencez.";
const LABEL: &str = "Libellé invalide. Limitez-le à 100 caractères.";
const BAD_SCOPE: &str = "Affectation invalide. Choisissez un usage et un profil enregistré.";
const BLOCKED: &str = "Le profil affecté à cet usage est inaccessible. Vérifiez le compte ou retirez son affectation.";
const BLOCKED_DEFAULT: &str =
    "Compte par défaut inaccessible. Sélectionnez un autre compte ou la session Windows.";
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Scope {
    Remote,
    Directory,
    Laps,
}
impl Scope {
    fn parse(value: &Value) -> Result<Self> {
        match value.as_str() {
            Some("remote") => Ok(Self::Remote),
            Some("directory") => Ok(Self::Directory),
            Some("laps") => Ok(Self::Laps),
            _ => Err(BAD_SCOPE.into()),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Remote => "remote",
            Self::Directory => "directory",
            Self::Laps => "laps",
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Remote => "Postes distants",
            Self::Directory => "Annuaire",
            Self::Laps => "Windows LAPS",
        }
    }
    fn matches(self, row: &Value) -> bool {
        row["scopes"]
            .as_array()
            .is_some_and(|values| values.iter().any(|v| v == self.name()))
    }
}
#[derive(Clone, Default)]
pub(super) struct Bindings {
    profiles: Vec<Value>,
    unreadable: bool,
    default_blocked: bool,
}
impl Bindings {
    fn refresh(&mut self, rows: &[Value]) {
        self.unreadable = false;
        self.profiles = rows
            .iter()
            .filter(|r| r["scopes"].as_array().is_some_and(|v| !v.is_empty()))
            .cloned()
            .collect();
    }
}
fn request_scope(v: &Value) -> Result<Option<Scope>> {
    let Some(value) = v.get("scope") else {
        return Ok(None);
    };
    let scope = Scope::parse(value)?;
    let id = field(v, "id");
    if v.get("makeDefault").is_some_and(|f| f != false)
        || v.get("isDefault").is_some_and(|f| f != false)
    {
        return Err(BAD_SCOPE.into());
    }
    match field(v, "action") {
        "UseAccount" if v["id"].as_str() == Some(id) && (id.is_empty() || id_ok(id)) => {
            Ok(Some(scope))
        }
        "SaveAccount" if v.get("id").is_none_or(|x| x == "") => Ok(Some(scope)),
        _ => Err(BAD_SCOPE.into()),
    }
}
fn assign(rows: &mut [Value], id: &str, scope: Scope) -> Result<()> {
    if !id.is_empty() && !rows.iter().any(|r| field(r, "id") == id) {
        return Err(MISSING.into());
    }
    for row in rows {
        if let Some(scopes) = row.get_mut("scopes").and_then(Value::as_array_mut) {
            scopes.retain(|v| v != scope.name());
        }
        if field(row, "id") == id {
            if let Some(scopes) = row.get_mut("scopes").and_then(Value::as_array_mut) {
                scopes.push(json!(scope.name()));
            } else {
                row["scopes"] = json!([scope.name()]);
            }
        }
    }
    Ok(())
}
fn valid(s: &str, n: usize) -> bool {
    !s.trim().is_empty() && s.encode_utf16().count() <= n && !s.chars().any(char::is_control)
}
fn login(user: &str) -> Result<String> {
    let s = user.trim();
    if !valid(s, 255) || s.contains(['/', '*', '?', '"']) {
        return Err(BAD.into());
    }
    if !s.contains(['\\', '@']) {
        let p = active();
        if p.domain.is_empty() || p.netbios.is_empty() {
            return Err("Indiquez le domaine avec le compte Windows ou utilisez une adresse de connexion complète.".into());
        }
        return Ok(format!("{}\\{s}", p.netbios));
    }
    if let Some((a, b)) = s.split_once(['\\', '@']) {
        if !a.is_empty() && !b.is_empty() && !b.contains(['\\', '@']) {
            return Ok(s.into());
        }
    }
    Err(BAD.into())
}
fn make_credential(v: &Value) -> Result<Credential> {
    let user = login(field(v, "user"))?;
    let pw = v["password"]
        .as_str()
        .filter(|s| !s.is_empty() && !s.contains('\0') && s.len() <= 16384)
        .ok_or(BAD)?;
    Ok(Credential {
        user,
        password: Zeroizing::new(pw.to_owned()),
    })
}
fn label(v: &Value, c: &Credential) -> Result<String> {
    let name = field(v, "label");
    let text = if name.is_empty() { &c.user } else { name };
    if !valid(text, 100) {
        return Err(LABEL.into());
    }
    Ok(text.to_owned())
}
fn id_ok(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|n| n.is_ascii_hexdigit())
}
fn parse_book(s: &str) -> Result<Vec<Value>> {
    if s.is_empty() {
        return Ok(vec![]);
    }
    let mut value: Value = serde_json::from_str(s).map_err(|_| INVALID)?;
    if value["Version"] != 1 {
        return Err(INVALID.into());
    }
    let Value::Array(entries) = value["Entries"].take() else {
        return Err(INVALID.into());
    };
    let mut ids = HashSet::new();
    let mut default = false;
    let mut bound = HashSet::new();
    for item in &entries {
        if let Some(scopes) = item.get("scopes") {
            for scope in scopes.as_array().ok_or(INVALID)? {
                if !bound.insert(Scope::parse(scope).map_err(|_| INVALID)?) {
                    return Err(INVALID.into());
                }
            }
        }
        let id = item["id"].as_str().filter(|s| id_ok(s)).ok_or(INVALID)?;
        let protected = item["protected"].as_str().ok_or(INVALID)?;
        if !ids.insert(id.to_ascii_lowercase())
            || !valid(field(item, "user"), 263)
            || protected.len() < 40
            || protected.len() % 2 != 0
            || !protected.bytes().all(|n| n.is_ascii_hexdigit())
            || !item["default"].is_boolean()
            || (default && item["default"] == true)
            || !item["label"].as_str().is_some_and(|s| valid(s, 100))
        {
            return Err(INVALID.into());
        }
        default |= item["default"] == true;
    }
    Ok(entries)
}
fn public(entries: &[Value], active: &str, message: &str) -> Value {
    let accounts: Vec<_> = entries
        .iter()
        .map(|r| {
            json!({
                "id":r["id"],"label":r["label"],"user":r["user"],"default":r["default"],
                "scopes":r["scopes"].as_array().cloned().unwrap_or_default()
            })
        })
        .collect();
    json!({"active":active,"accounts":accounts,"message":message})
}
// Une révision de mot de passe n'est pas une demande de changement de
// profil. Conserver le favori si le formulaire ne précise pas ce champ.
#[cfg(any(windows, test))]
fn favorite_change(rows: &[Value], key: &str, request: &Value) -> Result<(bool, bool)> {
    let before = rows
        .iter()
        .any(|r| field(r, "id").eq_ignore_ascii_case(key) && r["default"] == true);
    let after = match request.get("isDefault") {
        None => before,
        Some(Value::Bool(value)) => *value,
        _ => return Err("Choix du compte par défaut invalide.".into()),
    };
    Ok((after, after && !before))
}
fn update(mut rows: Vec<Value>, id: &str, mut replace: Option<Value>) -> Result<Vec<Value>> {
    if id.is_empty() && replace.is_none() {
        return Err("Sélectionnez un compte enregistré.".into());
    }
    if !id.is_empty() {
        let pos = rows
            .iter()
            .position(|r| field(r, "id").eq_ignore_ascii_case(id))
            .ok_or(MISSING)?;
        let previous = rows.remove(pos);
        if let (Some(next), Some(scopes)) = (replace.as_mut(), previous.get("scopes")) {
            next["scopes"] = scopes.clone();
        }
    }
    if let Some(item) = replace {
        if item["default"] == true {
            for r in &mut rows {
                r["default"] = json!(false);
            }
        }
        rows.push(item);
    }
    Ok(rows)
}

#[cfg(any(windows, test))]
fn load() -> Result<Vec<Value>> {
    parse_book(&system::read_book()?)
}
#[cfg(not(any(windows, test)))]
fn load() -> Result<Vec<Value>> {
    Ok(vec![])
}
#[cfg(any(windows, test))]
fn restore(row: &Value) -> Result<Credential> {
    Ok(Credential {
        user: field(row, "user").to_owned(),
        password: system::unprotect(field(row, "protected"))?,
    })
}
#[cfg(not(any(windows, test)))]
fn restore(_: &Value) -> Result<Credential> {
    Err(WINDOWS.into())
}
#[cfg(any(windows, test))]
use system::windows_user as session_user;
#[cfg(not(any(windows, test)))]
fn session_user() -> String {
    String::new()
}
// Une affectation, un favori ou un compte actif changé après l’aperçu l’annule.
fn book_seal(rows: &[Value], active: &str) -> String {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use ring::digest::{digest, SHA256};
    let seen = public(rows, active, "").to_string();
    URL_SAFE_NO_PAD.encode(&digest(&SHA256, seen.as_bytes()).as_ref()[..18])
}
impl Directory {
    /// Déplacement ou renommage qu’un changement de compte abandonne, par type.
    pub(crate) fn waiting(&mut self) -> Option<&'static str> {
        self.expire();
        self.pending.as_ref().map(|p| match p.plan.change {
            Change::Move(_) => "Déplacement d’un poste",
            Change::Rename { .. } => "Renommage d’un poste",
        })
    }
    /// Avant de supprimer un profil : usages touchés et compte qui prend la suite.
    pub(crate) fn delete_preview(&self, v: &Value) -> Data {
        self.delete_effects(&load()?, field(v, "id"))
    }
    fn delete_effects(&self, rows: &[Value], id: &str) -> Data {
        let row = rows.iter().find(|r| !id.is_empty() && field(r, "id").eq_ignore_ascii_case(id)).ok_or(MISSING)?;
        let common = self.active.eq_ignore_ascii_case(id);
        let session = || match session_user() {
            name if name.is_empty() => "Session Windows".to_owned(),
            name => format!("Session Windows · {name}"),
        };
        let next = match &self.account {
            _ if self.bindings.default_blocked => "Aucun : usage bloqué tant qu’un compte commun n’est pas choisi".to_owned(),
            Some(c) if !common => format!("Compte commun · {}", c.user),
            _ => session(),
        };
        let usages: Vec<_> = [Scope::Remote, Scope::Directory, Scope::Laps]
            .into_iter()
            .filter(|s| s.matches(row) || common && !rows.iter().any(|r| s.matches(r)))
            .map(|s| json!({"name":s.title(),"kind":if s.matches(row) { "Compte dédié" } else { "Compte commun" },"next":next}))
            .collect();
        Ok(json!({"label":row["label"],"user":row["user"],"default":row["default"],"usages":usages,
            "seal":book_seal(rows, &self.active)}))
    }
    // Les restrictions du carnet concernent la résolution des profils.
    // Elles ne changent ni l'identité ni les privilèges du processus local.
    pub(crate) fn windows_token(&self) -> Value {
        let mut token = crate::native::windows_token();
        token["bookUnreadable"] = json!(self.bindings.unreadable);
        token["commonBlocked"] = json!(self.bindings.default_blocked);
        token
    }

    // Résoudre exactement une identité. Une affectation illisible ne tente
    // jamais le compte commun ni l’identité implicite de la session Windows.
    fn resolve<T>(
        &self,
        scope: Scope,
        unlock: impl FnOnce(&Value) -> Result<Credential>,
        run: impl FnOnce(Option<&Credential>) -> Result<T>,
    ) -> Result<T> {
        if self.bindings.unreadable {
            return Err(INVALID.into());
        }
        if let Some(row) = self.bindings.profiles.iter().find(|r| scope.matches(r)) {
            let credential = unlock(row).map_err(|_| BLOCKED)?;
            return run(Some(&credential));
        }
        if self.bindings.default_blocked {
            return Err(BLOCKED_DEFAULT.into());
        }
        run(self.account.as_ref())
    }
    pub(super) fn directory_profile(&self) -> &str {
        self.bindings
            .profiles
            .iter()
            .find(|r| Scope::Directory.matches(r))
            .map(|r| field(r, "id"))
            .unwrap_or(&self.active)
    }
    /// Compte qui fera l’écriture, affiché avant l’accord. Son mot de passe n’est
    /// pas lu. Vide si cet usage est bloqué : l’envoi sera refusé.
    pub(crate) fn operator(&self) -> String {
        if self.bindings.unreadable {
            return String::new();
        }
        if let Some(row) = self.bindings.profiles.iter().find(|r| Scope::Directory.matches(r)) {
            return format!("{} · profil « {} »", field(row, "user"), field(row, "label"));
        }
        match &self.account {
            _ if self.bindings.default_blocked => String::new(),
            Some(c) => format!("{} · compte commun", c.user),
            None => format!("{} · session Windows", session_user()),
        }
    }
    pub(super) fn with_account<T>(
        &self,
        scope: Scope,
        run: impl FnOnce(Option<&Credential>) -> Result<T>,
    ) -> Result<T> {
        self.resolve(scope, restore, run)
    }
    fn changed(&mut self, rows: &[Value], message: &str) -> Value {
        self.clear_plans();
        self.bindings.refresh(rows);
        public(rows, &self.active, message)
    }
    #[cfg(any(windows, test))]
    fn assign_existing(
        &mut self,
        id: &str,
        scope: Scope,
        mut rows: Vec<Value>,
        unlock: impl FnOnce(&Value) -> Result<Credential>,
        write: impl FnOnce(&[Value]) -> Result<()>,
    ) -> Data {
        if !id.is_empty() {
            let row = rows.iter().find(|r| field(r, "id") == id).ok_or(MISSING)?;
            unlock(row).map_err(|_| BLOCKED)?;
        }
        assign(&mut rows, id, scope)?;
        write(&rows)?;
        let message = if id.is_empty() {
            "Cet usage reprend le compte actif commun."
        } else {
            "Profil affecté à cet usage. Le compte commun reste inchangé."
        };
        Ok(self.changed(&rows, message))
    }
    #[cfg(any(windows, test))]
    fn save_profile(
        &mut self,
        mut rows: Vec<Value>,
        key: &str,
        cred: Credential,
        scope: Option<Scope>,
        new_favorite: bool,
        write: impl FnOnce(&[Value]) -> Result<()>,
    ) -> Data {
        if let Some(scope) = scope {
            assign(&mut rows, key, scope)?;
        }
        let dedicated = rows.iter().any(|row| {
            field(row, "id").eq_ignore_ascii_case(key)
                && row["scopes"].as_array().is_some_and(|s| !s.is_empty())
        });
        write(&rows)?;
        let message = if scope.is_some() {
            "Compte vérifié, enregistré et affecté. Le compte commun reste inchangé."
        } else if dedicated && !new_favorite && !self.active.eq_ignore_ascii_case(key) {
            "Profil mis à jour. Affectations et compte commun conservés."
        } else {
            self.activate(key, Some(cred));
            "Compte vérifié, enregistré et actif."
        };
        Ok(self.changed(&rows, message))
    }
    pub fn init(&mut self) -> Value {
        self.clear_plans();
        self.active.clear();
        self.account = None;
        self.bindings = Bindings::default();
        let Ok(rows) = load() else {
            self.bindings.unreadable = true;
            return public(&[], "", INVALID);
        };
        self.bindings.refresh(&rows);
        let mut message = "";
        if let Some(row) = rows.iter().find(|r| r["default"] == true) {
            match restore(row) {
                Ok(c) => {
                    self.active = field(row, "id").to_owned();
                    self.account = Some(c);
                }
                Err(_) => {
                    self.bindings.default_blocked = true;
                    message = BLOCKED_DEFAULT
                }
            }
        }
        public(&rows, &self.active, message)
    }
    fn activate(&mut self, id: &str, credential: Option<Credential>) {
        self.clear_plans();
        self.active = id.to_owned();
        self.account = credential;
        self.bindings.default_blocked = false;
    }
    // Le verrou du carnet couvre la relecture et l’écriture. En cas d’échec
    // de DPAPI ou du registre, le profil utilisé par la fenêtre reste intact.
    #[cfg(any(windows, test))]
    fn choose_default(
        &mut self,
        id: &str,
        mut rows: Vec<Value>,
        unlock: impl FnOnce(&Value) -> Result<Credential>,
        write: impl FnOnce(&[Value]) -> Result<()>,
    ) -> Data {
        let credential = if id.is_empty() {
            None
        } else {
            let row = rows.iter().find(|r| field(r, "id") == id).ok_or(MISSING)?;
            Some(unlock(row)?)
        };
        let mut changed = false;
        for row in &mut rows {
            let chosen = field(row, "id") == id;
            if row["default"] != chosen {
                row["default"] = json!(chosen);
                changed = true;
            }
        }
        if changed {
            write(&rows)?;
        }
        self.activate(id, credential);
        let message = if id.is_empty() {
            "Session Windows active. Aucun profil par défaut au prochain lancement."
        } else {
            "Compte actif et choisi par défaut au prochain lancement."
        };
        Ok(self.changed(&rows, message))
    }
    pub(super) fn accounts(&mut self, v: &Value) -> Data {
        let action = field(v, "action");
        let id = field(v, "id");
        let scope = request_scope(v)?;
        if !id.is_empty() && !id_ok(id) {
            return Err(MISSING.into());
        }
        if action == "UseAccount" {
            if let Some(usage) = scope {
                #[cfg(any(windows, test))]
                {
                    let _guard = system::lock("Accounts")?;
                    return self.assign_existing(id, usage, load()?, restore, system::write_book);
                }
                #[cfg(not(any(windows, test)))]
                {
                    let _ = usage;
                    return Err(WINDOWS.into());
                }
            }
            if v.get("makeDefault").is_some_and(|x| !x.is_boolean()) {
                return Err("Choix du compte par défaut invalide.".into());
            }
            if v["makeDefault"] == true {
                // Seule la chaîne vide explicite peut retirer le favori.
                if v["id"].as_str() != Some(id) {
                    return Err(MISSING.into());
                }
                #[cfg(any(windows, test))]
                {
                    let _guard = system::lock("Accounts")?;
                    return self.choose_default(id, load()?, restore, system::write_book);
                }
                #[cfg(not(any(windows, test)))]
                return Err(WINDOWS.into());
            }
            let rows = load()?;
            if id.is_empty() {
                self.activate("", None);
                return Ok(self.changed(&rows, "Session Windows active."));
            }
            let row = rows.iter().find(|r| field(r, "id") == id).ok_or(MISSING)?;
            self.activate(id, Some(restore(row)?));
            return Ok(self.changed(&rows, "Compte actif mis à jour."));
        }
        if action == "DeleteAccount" {
            if id.is_empty() {
                return Err(MISSING.into());
            }
            #[cfg(any(windows, test))]
            {
                let _guard = system::lock("Accounts")?;
                let rows = load()?;
                // L’aperçu montré à l’écran doit encore dire vrai.
                if field(v, "seal") != book_seal(&rows, &self.active) {
                    return Err(STALE_BOOK.into());
                }
                let rows = update(rows, id, None)?;
                system::write_book(&rows)?;
                if self.active.eq_ignore_ascii_case(id) {
                    self.activate("", None);
                }
                return Ok(self.changed(
                    &rows,
                    "Compte supprimé. Les usages associés reprennent le compte commun.",
                ));
            }
            #[cfg(not(any(windows, test)))]
            return Err(WINDOWS.into());
        }
        let cred = make_credential(v)?;
        let title = if action == "SaveAccount" {
            label(v, &cred)?
        } else {
            String::new()
        };
        #[cfg(any(windows, test))]
        {
            system::check(&cred)?;
            match action {
                "TestAccount" => Ok(public(
                    &load().unwrap_or_default(),
                    &self.active,
                    "Compte vérifié. Aucun changement enregistré.",
                )),
                "SessionAccount" => {
                    let rows = load()?;
                    self.activate("session", Some(cred));
                    Ok(self.changed(&rows, "Compte actif dans cette fenêtre uniquement."))
                }
                "SaveAccount" => {
                    let _guard = system::lock("Accounts")?;
                    let previous = load()?;
                    let key = if id.is_empty() {
                        system::new_id()?
                    } else {
                        id.to_owned()
                    };
                    let (favorite, new_favorite) = favorite_change(&previous, &key, v)?;
                    let protected = system::protect(cred.password.as_str())?;
                    let item = json!({"id":key,"user":cred.user,"label":title,"default":favorite,"protected":protected});
                    let rows = update(previous, id, Some(item))?;
                    self.save_profile(rows, &key, cred, scope, new_favorite, system::write_book)
                }
                _ => Err("Commande de compte inconnue.".into()),
            }
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = title;
            Err(WINDOWS.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "0123456789abcdef0123456789abcdef";
    fn row() -> Value {
        json!({"id":ID,"label":"Technicien","user":"WXDEMO\\test","default":true,"protected":"ca".repeat(200)})
    }
    fn fake(user: &str) -> Credential {
        make_credential(&json!({"user":user,"password":"fictif"})).unwrap()
    }
    fn second() -> Value {
        let mut r = row();
        r["id"] = json!("b".repeat(32));
        r["user"] = json!("WXDEMO\\technicien");
        r["default"] = json!(false);
        r
    }
    fn book(rows: &[Value]) -> Result<Vec<Value>> {
        parse_book(&json!({"Version":1,"Entries":rows}).to_string())
    }
    #[test]
    fn local_diagnostic_is_separate_from_profiles_and_book_errors() {
        let mut directory = Directory::default();
        let before = directory.windows_token();
        directory.activate("session", Some(fake(r"WXDEMO\utilisateur")));
        directory.bindings.refresh(&[row()]);
        let after = directory.windows_token();
        assert!(before == after);
        assert_eq!(after["bookUnreadable"], false);
        assert_eq!(after["commonBlocked"], false);
        directory.bindings.default_blocked = true;
        directory.bindings.unreadable = true;
        let blocked = directory.windows_token();
        assert_eq!(blocked["bookUnreadable"], true);
        assert_eq!(blocked["commonBlocked"], true);
        assert!(blocked.get("protected").is_none() && blocked.get("password").is_none());
    }
    #[test]
    fn v1_sans_affectation_ou_liste_restreinte_par_profil() {
        let mut rows = vec![row(), second()];
        assert_eq!(book(&rows).unwrap(), rows);
        let id = "b".repeat(32);
        assign(&mut rows, &id, Scope::Directory).unwrap();
        assert_eq!(book(&rows).unwrap(), rows);
        assert!(rows[0].get("scopes").is_none());
        assign(&mut rows, &id, Scope::Laps).unwrap();
        assert_eq!(rows[1]["scopes"], json!(["directory", "laps"]));
        assign(&mut rows, ID, Scope::Directory).unwrap();
        assert_eq!(rows[1]["scopes"], json!(["laps"]));
        assert_eq!(rows[0]["scopes"], json!(["directory"]));
        let changed = update(rows.clone(), ID, Some(row())).unwrap();
        assert_eq!(changed[1]["scopes"], json!(["directory"]));
        assert_eq!(book(&changed).unwrap(), changed);
        for bad in [
            json!(null),
            json!("laps"),
            json!(["remote", "remote"]),
            json!(["laps"]),
            json!(["unknown"]),
            json!([null]),
        ] {
            let mut invalid = rows.clone();
            invalid[0]["scopes"] = bad;
            assert!(book(&invalid).is_err());
        }
    }
    #[test]
    fn l_apercu_de_suppression_nomme_les_usages_et_le_repli() {
        let id = "b".repeat(32);
        let mut rows = vec![row(), second()];
        assign(&mut rows, &id, Scope::Directory).unwrap();
        assign(&mut rows, &id, Scope::Laps).unwrap();
        let mut d = Directory::default();
        d.activate(ID, Some(fake("commun")));
        d.bindings.refresh(&rows);
        let names = |v: &Value| v["usages"].as_array().unwrap().iter()
            .map(|u| format!("{} · {}", string_of(&u["name"]), string_of(&u["next"]))).collect::<Vec<_>>();
        let seen = d.delete_effects(&rows, &id).unwrap();
        let common = format!("Compte commun · {}", fake("commun").user);
        assert_eq!(names(&seen), [format!("Annuaire · {common}"), format!("Windows LAPS · {common}")]);
        // Le compte commun lui-même : seuls les usages sans profil dédié changent.
        let seen = d.delete_effects(&rows, ID).unwrap();
        assert_eq!(seen["default"], true);
        assert!(matches!(&names(&seen)[..], [one] if one.starts_with("Postes distants · Session Windows")));
        // Un autre profil enregistré, sans usage ni activité, ne touche rien.
        assign(&mut rows, "", Scope::Laps).unwrap();
        assign(&mut rows, "", Scope::Directory).unwrap();
        assert!(names(&d.delete_effects(&rows, &id).unwrap()).is_empty());
        // Un compte commun bloqué n’est jamais présenté comme un repli.
        assign(&mut rows, &id, Scope::Laps).unwrap();
        d.activate("", None);
        d.bindings.default_blocked = true;
        assert!(names(&d.delete_effects(&rows, &id).unwrap())[0].contains("bloqué"));
        for bad in ["", "c"] {
            assert_eq!(d.delete_effects(&rows, bad).unwrap_err(), MISSING);
        }
        let text = d.delete_effects(&rows, &id).unwrap().to_string();
        assert!(!text.contains("protected") && !text.contains("caca"));
    }
    #[test]
    fn un_usage_modifie_apres_l_apercu_annule_la_suppression() {
        let mut rows = vec![row(), second()];
        let first = book_seal(&rows, ID);
        assert_ne!(first, book_seal(&rows, ""));
        assign(&mut rows, ID, Scope::Laps).unwrap();
        assert_ne!(first, book_seal(&rows, ID));
    }
    fn string_of(v: &Value) -> &str {
        v.as_str().unwrap()
    }
    #[test]
    fn affectation_et_retrait_explicites_seulement() {
        for value in [
            json!({"action":"UseAccount","id":"","scope":"laps"}),
            json!({"action":"UseAccount","id":ID,"scope":"directory"}),
            json!({"action":"SaveAccount","id":"","scope":"remote","isDefault":false}),
            json!({"action":"SaveAccount","scope":"remote"}),
        ] {
            assert!(request_scope(&value).unwrap().is_some());
        }
        assert!(request_scope(&json!({"action":"UseAccount","id":ID}))
            .unwrap()
            .is_none());
        for v in [
            json!({"action":"UseAccount","scope":"laps"}),
            json!({"action":"UseAccount","id":null,"scope":"laps"}),
            json!({"action":"UseAccount","id":" ","scope":"directory"}),
            json!({"action":"UseAccount","id":ID,"scope":"remote","makeDefault":true}),
            json!({"action":"UseAccount","id":ID,"scope":"admin"}),
            json!({"action":"UseAccount","id":ID,"scope":null}),
            json!({"action":"SaveAccount","id":"","scope":"remote","isDefault":true}),
            json!({"action":"SaveAccount","id":ID,"scope":"remote"}),
            json!({"action":"DeleteAccount","id":ID,"scope":"laps"}),
        ] {
            assert!(request_scope(&v).is_err());
        }
    }
    #[test]
    fn partage_sans_dupliquer_ni_changer_le_compte_commun() {
        let mut d = Directory::default();
        d.activate("session", Some(fake("commun")));
        let id = "b".repeat(32);
        let mut rows = vec![row(), second()];
        assign(&mut rows, &id, Scope::Remote).unwrap();
        d.secret = Some(Temporary {
            target: "PC-TEST".into(),
            since: Instant::now(),
            password: Zeroizing::new("fictif".to_string()),
            receipt: Value::Null,
        });
        d.present(Plan {
            target: "PC-TEST".into(),
            machine: Machine {
                guid: [1; 16],
                dn: format!("CN=PC-TEST,{PARENT}"),
                dns: format!("PC-TEST.{DOMAIN}"),
            },
            change: Change::Rename {
                name: "PC-NEW".into(),
                follow: None,
            },
        });
        let mut stored = vec![];
        let out = d
            .assign_existing(
                &id,
                Scope::Laps,
                rows,
                |_| Ok(fake("technicien")),
                |r| {
                    stored = book(r)?;
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(d.active, "session");
        assert_eq!(out["active"], "session");
        assert!(d.secret.is_none() && d.pending.is_none());
        assert_eq!(d.bindings.profiles.len(), 1);
        assert_eq!(out["accounts"][1]["scopes"], json!(["remote", "laps"]));
        assert!(!out.to_string().contains("protected"));
        assert!(!out.to_string().contains("fictif"));
        assert_eq!(stored[0], row());
        assert_eq!(stored[1]["protected"], second()["protected"]);
        for scope in [Scope::Remote, Scope::Laps, Scope::Directory] {
            let user = d
                .resolve(
                    scope,
                    |r| Ok(fake(field(r, "user"))),
                    |cred| Ok(cred.unwrap().user.clone()),
                )
                .unwrap();
            assert_eq!(
                user,
                if scope == Scope::Directory {
                    r"WXDEMO\commun"
                } else {
                    r"WXDEMO\technicien"
                }
            );
        }
        let out = d
            .assign_existing("", Scope::Remote, stored, |_| panic!(), |_| Ok(()))
            .unwrap();
        assert_eq!(out["accounts"][1]["scopes"], json!(["laps"]));
        assert_eq!(
            d.resolve(Scope::Remote, |_| panic!(), |c| Ok(c.unwrap().user.clone()))
                .unwrap(),
            r"WXDEMO\commun"
        );
    }
    #[test]
    fn aucun_repli_ni_ecriture_sur_echec() {
        let mut d = Directory::default();
        d.activate("session", Some(fake("commun")));
        let mut rows = vec![row()];
        assign(&mut rows, ID, Scope::Directory).unwrap();
        d.bindings.refresh(&rows);
        assert_eq!(
            d.resolve::<()>(Scope::Directory, |_| Err("DPAPI".into()), |_| panic!())
                .unwrap_err(),
            BLOCKED
        );
        assert!(d
            .resolve(Scope::Remote, |_| panic!(), |c| Ok(c.is_some()))
            .unwrap());
        assert!(d
            .assign_existing(
                ID,
                Scope::Remote,
                rows.clone(),
                |_| Err("DPAPI".into()),
                |_| panic!()
            )
            .is_err());
        assert!(d
            .assign_existing(
                ID,
                Scope::Remote,
                rows.clone(),
                |_| Ok(fake("test")),
                |_| Err("registre".into())
            )
            .is_err());
        assert!(d
            .assign_existing(
                &"f".repeat(32),
                Scope::Remote,
                rows.clone(),
                |_| panic!(),
                |_| panic!()
            )
            .is_err());
        assert_eq!(d.bindings.profiles, rows);
        assert_eq!(d.active, "session");
        d.bindings.default_blocked = true;
        assert!(d
            .resolve::<()>(Scope::Remote, |_| panic!(), |_| panic!())
            .is_err());
        assert!(d
            .resolve(
                Scope::Directory,
                |_| Ok(fake("annuaire")),
                |c| Ok(c.is_some())
            )
            .unwrap());
        d.bindings.unreadable = true;
        assert!(d
            .resolve::<()>(Scope::Directory, |_| panic!(), |_| panic!())
            .is_err());
    }
    #[test]
    fn edition_du_profil_dedie_ne_change_pas_le_compte_commun() {
        let id = "b".repeat(32);
        for request in [
            json!({}),
            json!({"isDefault":false}),
            json!({"isDefault":true}),
        ] {
            let mut d = Directory::default();
            d.activate(ID, Some(fake("commun")));
            let mut rows = vec![row(), second()];
            assign(&mut rows, &id, Scope::Directory).unwrap();
            assign(&mut rows, &id, Scope::Remote).unwrap();
            let (favorite, new_favorite) = favorite_change(&rows, &id, &request).unwrap();
            let mut item = second();
            item["protected"] = json!("ab".repeat(200));
            item["default"] = json!(favorite);
            let changed = update(rows, &id, Some(item)).unwrap();
            let out = d
                .save_profile(changed, &id, fake("renouvele"), None, new_favorite, |r| {
                    assert_eq!(r[1]["scopes"], json!(["directory", "remote"]));
                    assert_eq!(r[1]["protected"], "ab".repeat(200));
                    Ok(())
                })
                .unwrap();
            if request["isDefault"] == true {
                assert_eq!(out["active"], id);
                assert_eq!(d.credentials().unwrap().0, r"WXDEMO\renouvele");
            } else {
                assert_eq!(out["active"], ID);
                assert_eq!(d.credentials().unwrap().0, r"WXDEMO\commun");
            }
            assert_eq!(d.bindings.profiles[0]["protected"], "ab".repeat(200));
        }
        let mut d = Directory::default();
        d.activate(&id, Some(fake("ancien")));
        let mut rows = vec![row(), second()];
        assign(&mut rows, &id, Scope::Directory).unwrap();
        assert_eq!(
            favorite_change(&rows, ID, &json!({})).unwrap(),
            (true, false)
        );
        assert_eq!(
            favorite_change(&rows, ID, &json!({"isDefault":true})).unwrap(),
            (true, false)
        );
        d.save_profile(rows, &id, fake("nouveau"), None, false, |_| Ok(()))
            .unwrap();
        assert_eq!(d.credentials().unwrap().0, r"WXDEMO\nouveau");
    }
    #[test]
    fn nouveau_profil_affecte_en_une_ecriture() {
        let mut d = Directory::default();
        d.activate(ID, Some(fake("principal")));
        let mut rows = vec![row(), second()];
        assign(&mut rows, ID, Scope::Laps).unwrap();
        let id = "b".repeat(32);
        assert!(d
            .save_profile(
                rows.clone(),
                &id,
                fake("autre"),
                Some(Scope::Laps),
                false,
                |_| Err("registre".into())
            )
            .is_err());
        assert!(d.bindings.profiles.is_empty());
        let reply = d
            .save_profile(rows, &id, fake("autre"), Some(Scope::Laps), false, |r| {
                assert!(r[0]["default"] == true && r[1]["default"] == false);
                assert_eq!(r[0]["scopes"], json!([]));
                assert_eq!(r[1]["scopes"], json!(["laps"]));
                Ok(())
            })
            .unwrap();
        assert_eq!(reply["active"], ID);
        assert_eq!(d.credentials().unwrap().0, r"WXDEMO\principal");
    }
    #[test]
    fn favori_existant_et_retrait_sans_reecrire_les_secrets() {
        let mut dir = Directory::default();
        let id = "b".repeat(32);
        let mut second = row();
        second["id"] = json!(id);
        second["default"] = json!(false);
        let mut saved = Vec::new();
        let result = dir
            .choose_default(
                &id,
                vec![row(), second],
                |r| {
                    assert_eq!(r["id"], id);
                    make_credential(&json!({"user":"demo","password":"fictif"}))
                },
                |rows| {
                    saved = rows.to_vec();
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(result["active"], id);
        assert_eq!(result["accounts"][0]["default"], false);
        assert_eq!(result["accounts"][1]["default"], true);
        assert_eq!(saved[1]["protected"], row()["protected"]);
        assert!(!result.to_string().contains("protected"));
        assert!(!result.to_string().contains("fictif"));
        let cleared = dir
            .choose_default(
                "",
                saved,
                |_| panic!(),
                |rows| {
                    assert!(rows.iter().all(|r| r["default"] == false));
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(cleared["accounts"].as_array().unwrap().len(), 2);
        assert_eq!(cleared["active"], "");
        assert!(dir.credentials().is_none());
    }
    #[test]
    fn echec_du_favori_preserve_le_compte_actif() {
        let mut dir = Directory::default();
        dir.activate(
            "session",
            Some(make_credential(&json!({"user":"demo","password":"fictif"})).unwrap()),
        );
        for v in [
            json!({"action":"UseAccount","makeDefault":true}),
            json!({"action":"UseAccount","id":" ","makeDefault":true}),
            json!({"action":"UseAccount","id":null,"makeDefault":true}),
            json!({"action":"UseAccount","id":"","makeDefault":"false"}),
        ] {
            assert!(dir.accounts(&v).is_err());
        }
        assert!(dir
            .choose_default("absent", vec![row()], |_| panic!(), |_| panic!())
            .is_err());
        assert!(dir
            .choose_default(ID, vec![row()], |_| Err("DPAPI".into()), |_| panic!())
            .is_err());
        assert!(dir
            .choose_default("", vec![row()], |_| panic!(), |_| Err("registre".into()))
            .is_err());
        assert_eq!(dir.active, "session");
        assert!(dir.credentials().is_some());
    }
    #[test]
    fn le_carnet_public_ne_contient_aucun_secret() {
        let mut item = row();
        item["private"] = json!("jamais");
        let text = json!({"Version":1,"Entries":[item]}).to_string();
        let data = parse_book(&text).unwrap();
        let out = public(&data, ID, "ok");
        assert_eq!(
            out["accounts"][0],
            json!({"id":ID,"label":"Technicien","user":"WXDEMO\\test","default":true,"scopes":[]})
        );
        assert!(!out.to_string().contains("jamais"));
        assert!(!out.to_string().contains("protected"));
    }
    #[test]
    fn carnet_invalide_ou_duplique() {
        for value in [
            json!({"Version":2,"Entries":[]}),
            json!({"Version":1,"Entries":{}}),
            json!({"Version":1,"Entries":[row(),row()]}),
            json!({"Version":1,"Entries":[{"id":ID,"protected":"secret"}]}),
        ] {
            assert!(parse_book(&value.to_string()).is_err());
        }
        assert!(update(vec![row()], "absent", None).is_err());
        assert!(update(vec![row()], "", None).is_err());
        assert!(update(vec![row()], ID, None).unwrap().is_empty());
    }
    #[test]
    fn modification_et_compte_par_defaut_unique() {
        let mut next = row();
        next["id"] = Value::from("b".repeat(32));
        let list = update(vec![row()], "", Some(next)).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0]["default"], false);
        assert_eq!(list[1]["default"], true);
        let replaced = update(list, ID, Some(row())).unwrap();
        assert_eq!(replaced[1]["id"], ID);
        assert_eq!(replaced[0]["default"], false);
    }
    #[test]
    fn identites_et_validation_des_champs() {
        assert_eq!(login(" technicien ").unwrap(), "WXDEMO\\technicien");
        assert_eq!(login("a@domaine.invalid").unwrap(), "a@domaine.invalid");
        for bad in ["", "a@@b", "Dom\\", "a\\b\\c", "a\0b", &"x".repeat(256)] {
            assert!(login(bad).is_err());
        }
        let input = json!({"user":"tech","password":" fictif "});
        let c = make_credential(&input).unwrap();
        assert_eq!(c.password.as_str(), " fictif ");
        assert_eq!(label(&input, &c).unwrap(), "WXDEMO\\tech");
        assert!(label(&json!({"label":"x".repeat(101)}), &c).is_err());
        assert!(make_credential(&json!({"user":"tech","password":"secret\0"})).is_err());
        let mut dir = Directory::default();
        dir.activate("session", Some(c));
        assert_eq!(dir.credentials(), Some(("WXDEMO\\tech", " fictif ")));
        dir.activate("", None);
        assert!(dir.credentials().is_none());
    }
}

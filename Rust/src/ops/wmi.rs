//! Session COM propre au fil de travail. Authentification DCOM avec confidentialité
//! des paquets, y compris sur les énumérateurs et les résultats semi-synchrones.
use super::*;
use windows::{
    core::{w, IUnknown, Interface, BSTR, HSTRING},
    Win32::System::{
        Com::*,
        Ole::*,
        Rpc::{RPC_C_AUTHN_DEFAULT, RPC_C_AUTHZ_DEFAULT, SEC_WINNT_AUTH_IDENTITY_UNICODE},
        Variant::*,
        Wmi::*,
    },
};
use std::cell::RefCell;
use zeroize::{Zeroize, Zeroizing};
const TIMEOUT: &str = "Délai de lecture WMI dépassé.";
const RESPONSE: &str = "Réponse WMI absente ou incorrecte.";

fn error(e: windows::core::Error) -> String {
    error_code(e.code().0 as u32)
}

// Le texte COM peut inclure le login, le nom de la machine ou des détails
// du fournisseur. Seuls des libellés fixes et le HRESULT sont affichés.
fn error_code(code: u32) -> String {
    let detail = match code {
        0x80070005 | 0x80041003 => "Accès WMI refusé. Vérifiez les droits WMI et DCOM du compte actif.",
        0x8007052e | 0x8009030c => "Authentification Windows refusée. Vérifiez le domaine, l’identifiant et le mot de passe dans Comptes.",
        0x80070532 => "Mot de passe Windows expiré. Mettez à jour le profil dans Comptes.",
        0x80070533 => "Compte Windows désactivé. Choisissez un autre compte autorisé.",
        0x80070775 => "Compte Windows verrouillé. Vérifiez son état avant de réessayer.",
        0x800706ba | 0x800706be => "Service RPC indisponible. Vérifiez le poste, le réseau et le pare-feu.",
        0x80070035 | 0x80070043 => "Chemin réseau inaccessible. Vérifiez le nom du poste et le réseau.",
        0x8004100e => NO_SPACE,
        0x80041010 => "La classe WMI demandée est absente sur ce poste.",
        0x80010002 | 0x80041032 => return STOPPED.into(),
        0x800705b4 | 0x80043001 | 0x80041069 => TIMEOUT,
        _ => "Lecture CIM/DCOM impossible.",
    };
    format!("{detail} (0x{code:08X})")
}

struct Apartment(bool);
impl Apartment {
    fn new(cancellable: bool) -> Res<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(error)?;
            Ok(Self(cancellable && CoEnableCallCancellation(None).is_ok()))
        }
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            if self.0 {
                let _ = CoDisableCallCancellation(None);
            }
            CoUninitialize();
        }
    }
}
pub(super) fn cancel(thread: u32) {
    if thread == 0 {
        return;
    }
    if let Ok(_apt) = Apartment::new(false) {
        unsafe {
            let _ = CoCancelCall(thread, 0);
        }
    }
}

fn wide(s: &str) -> Zeroizing<Vec<u16>> {
    Zeroizing::new(s.encode_utf16().collect())
}
fn blanket(proxy: &impl Interface, cred: Cred<'_>) -> Res<()> {
    let (login, password) = cred.unwrap_or_default();
    let (domain, user) = login.split_once('\\').unwrap_or(("", login));
    let (mut user, mut domain, mut password) = (wide(user), wide(domain), wide(password));
    let auth = COAUTHIDENTITY {
        User: user.as_mut_ptr(),
        UserLength: user.len() as u32,
        Domain: if domain.is_empty() {
            std::ptr::null_mut()
        } else {
            domain.as_mut_ptr()
        },
        DomainLength: domain.len() as u32,
        Password: password.as_mut_ptr(),
        PasswordLength: password.len() as u32,
        Flags: SEC_WINNT_AUTH_IDENTITY_UNICODE.0,
    };
    // Le blanket s’applique à l’interface utilisée, pas à une copie du proxy.
    let raw = proxy.as_raw();
    let unknown = unsafe { IUnknown::from_raw_borrowed(&raw) }.ok_or(RESPONSE)?;
    unsafe {
        CoSetProxyBlanket(
            unknown,
            RPC_C_AUTHN_DEFAULT as u32,
            RPC_C_AUTHZ_DEFAULT,
            COLE_DEFAULT_PRINCIPAL,
            RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            cred.map(|_| std::ptr::from_ref(&auth).cast()),
            EOAC_NONE,
        )
    }
    .map_err(error)
}

fn property(obj: &IWbemClassObject, key: &str) -> Option<String> {
    let mut v = VARIANT::default();
    unsafe { obj.Get(&HSTRING::from(key), 0, &mut v, None, None) }.ok()?;
    // VARIANT et BSTR possèdent chacun leur destructeur fourni par windows-rs.
    let ty = v.vt();
    if ty == VT_BOOL {
        return bool::try_from(&v).ok().map(|b| b.to_string());
    }
    if ty.0 == (VT_ARRAY.0 | VT_BSTR.0) {
        unsafe {
            let array = v.Anonymous.Anonymous.Anonymous.parray;
            if array.is_null()
                || SafeArrayGetDim(array) != 1
                || SafeArrayGetElemsize(array) as usize != std::mem::size_of::<BSTR>()
            {
                return None;
            }
            let start = SafeArrayGetLBound(array, 1).ok()?;
            let end = SafeArrayGetUBound(array, 1).ok()?;
            let mut items = Vec::new();
            for index in (start..=end).take(64) {
                let mut value = BSTR::new();
                SafeArrayGetElement(array, &index, std::ptr::from_mut(&mut value).cast()).ok()?;
                items.push(safe(&value.to_string()));
            }
            return Some(items.join(", "));
        }
    }
    if !matches!(
        ty,
        VT_BSTR
            | VT_I1
            | VT_UI1
            | VT_I2
            | VT_UI2
            | VT_I4
            | VT_UI4
            | VT_I8
            | VT_UI8
            | VT_INT
            | VT_UINT
    ) {
        return None;
    }
    let s = BSTR::try_from(&v).ok()?;
    (s.len() <= 32767).then(|| s.to_string())
}

fn open(locator: &IWbemLocator, name: &str, space: Space, cred: Cred<'_>) -> Res<IWbemServices> {
    let resource = if name == "." {
        space.path().to_owned()
    } else {
        format!(r"\\{name}\{}", space.path())
    };
    let (login, secret) = cred.unwrap_or_default();
    let password = BSTR::from_wide(&wide(secret));
    let result = unsafe {
        locator.ConnectServer(
            &BSTR::from(resource),
            &BSTR::from(login),
            &password,
            &BSTR::new(),
            WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
            &BSTR::new(),
            None,
        )
    };
    // BSTR::from(&str) créerait aussi un Vec UTF-16 non effacé.
    let len = password.len();
    if len > 0 {
        let ptr = password.into_raw();
        unsafe {
            std::slice::from_raw_parts_mut(ptr.cast_mut(), len).zeroize();
            drop(BSTR::from_raw(ptr));
        }
    }
    result.map_err(error)
}

pub(super) struct Session<'a> {
    proxy: IWbemServices,
    // Ouverts à la demande : la plupart des outils ne lisent que root\cimv2.
    others: RefCell<Vec<(Space, IWbemServices)>>,
    locator: IWbemLocator,
    name: String,
    cred: Cred<'a>,
    stop: Stop<'a>,
    timeout: Duration,
    // Après libération de tous les proxies COM.
    _apt: Apartment,
}
impl<'a> Session<'a> {
    pub(super) fn connect(name: &str, cred: Cred<'a>, stop: Stop<'a>, fleet: bool) -> Res<Self> {
        check(stop)?;
        let apt = Apartment::new(fleet)?;
        let locator: IWbemLocator =
            unsafe { CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) }.map_err(error)?;
        let cred = if name == "." { None } else { cred };
        let proxy = open(&locator, name, Space::Base, cred)?;
        check(stop)?;
        blanket(&proxy, cred)?;
        Ok(Self {
            proxy,
            others: RefCell::default(),
            locator,
            name: name.into(),
            cred,
            stop,
            timeout: Duration::from_secs(if fleet { 6 } else { 12 }),
            _apt: apt,
        })
    }
}
impl Session<'_> {
    fn space(&self, space: Space) -> Res<IWbemServices> {
        if space == Space::Base {
            return Ok(self.proxy.clone());
        }
        if let Some((_, proxy)) = self.others.borrow().iter().find(|(s, _)| *s == space) {
            return Ok(proxy.clone());
        }
        let proxy = open(&self.locator, &self.name, space, self.cred)?;
        blanket(&proxy, self.cred)?;
        self.others.borrow_mut().push((space, proxy.clone()));
        Ok(proxy)
    }
    fn read(&self, space: Space, wql: &str, limit: usize) -> Res<Vec<Row>> {
        check(self.stop)?;
        let proxy = self.space(space)?;
        let started = Instant::now();
        let (fields, table) = wql
            .strip_prefix("SELECT ")
            .and_then(|v| v.split_once(" FROM "))
            .ok_or(RESPONSE)?;
        let fields = fields.split(',').map(str::trim).collect::<Vec<_>>();
        // Seules ces classes servent ensuite de cible à une méthode.
        let locatable = table == "Win32_OperatingSystem" || table == "Win32_PrintJob";
        let flags = WBEM_GENERIC_FLAG_TYPE(
            WBEM_FLAG_FORWARD_ONLY.0
                | WBEM_FLAG_RETURN_IMMEDIATELY.0
                | if locatable {
                    WBEM_FLAG_ENSURE_LOCATABLE.0
                } else {
                    0
                },
        );
        let cursor =
            unsafe { proxy.ExecQuery(&BSTR::from("WQL"), &BSTR::from(wql), flags, None) }
                .map_err(error)?;
        blanket(&cursor, self.cred)?;
        let mut rows = Vec::new();
        while rows.len() < limit {
            check(self.stop)?;
            let remaining = self.timeout.saturating_sub(started.elapsed()).as_millis();
            if remaining == 0 {
                return Err(TIMEOUT.into());
            }
            let mut data = [const { None }; 16];
            let mut count = 0;
            let n = (limit - rows.len()).min(data.len());
            let hr = unsafe { cursor.Next(remaining.min(500) as i32, &mut data[..n], &mut count) };
            hr.ok().map_err(error)?;
            if count as usize > n {
                return Err(RESPONSE.into());
            }
            for object in data.into_iter().take(count as usize) {
                let object = object.ok_or(RESPONSE)?;
                let mut row = Row::default();
                for &key in &fields {
                    if let Some(value) = property(&object, key) {
                        row.0.insert(key.into(), value);
                    }
                }
                if locatable {
                    if let Some(path) = property(&object, "__RELPATH") {
                        row.0.insert("__RELPATH".into(), path);
                    }
                }
                rows.push(row);
            }
            if hr.0 == WBEM_S_FALSE.0 || (count == 0 && hr.0 != WBEM_S_TIMEDOUT.0) {
                break;
            }
        }
        Ok(rows)
    }
    /// Paramètres d’entrée d’une méthode, remplis par l’appelant.
    fn input(&self, class: &str, method: &str) -> Res<IWbemClassObject> {
        let mut object = None;
        let mut input = None;
        unsafe {
            self.proxy
                .GetObject(
                    &BSTR::from(class),
                    WBEM_GENERIC_FLAG_TYPE(0),
                    None,
                    Some(&mut object),
                    None,
                )
                .map_err(error)?;
            object
                .ok_or(RESPONSE)?
                .GetMethod(&HSTRING::from(method), 0, &mut input, std::ptr::null_mut())
                .map_err(error)?;
            input.ok_or(RESPONSE)?.SpawnInstance(0).map_err(error)
        }
    }
    /// Accès refusé : rien n’a changé. Toute autre erreur laisse le doute.
    fn unsent(code: u32) -> String {
        if matches!(code, 0x80070005 | 0x80041003) {
            crate::effects::refused();
            error_code(code)
        } else {
            UNCERTAIN.into()
        }
    }
    fn delete(&self, path: &str) -> Res<u32> {
        let mut call = None;
        crate::effects::sending();
        unsafe {
            self.proxy.DeleteInstance(
                &BSTR::from(path),
                WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
                Some(&mut call),
            )
        }
        .map_err(|e| Self::unsent(e.code().0 as u32))?;
        let call = call.ok_or(UNCERTAIN)?;
        blanket(&call, self.cred).map_err(|_| UNCERTAIN)?;
        match unsafe { call.GetCallStatus(12000) } {
            Ok(0) => Ok(0),
            // Le travail a pu finir de s’imprimer entre la relecture et la demande.
            Ok(code) if code as u32 == 0x80041002 => Ok(0),
            Ok(code) => Err(Self::unsent(code as u32)),
            Err(_) => Err(UNCERTAIN.into()),
        }
    }
}
impl Cim for Session<'_> {
    fn query(&self, wql: &str, limit: usize) -> Res<Vec<Row>> {
        self.read(Space::Base, wql, limit)
    }
    fn query_in(&self, space: Space, wql: &str, limit: usize) -> Res<Vec<Row>> {
        self.read(space, wql, limit)
    }
    fn invoke(&self, method: Method<'_>) -> Res<u32> {
        // Seuls les services de la liste, l’instance OS et le travail d’impression
        // relus juste avant sont accessibles. Aucun nom de classe ou de méthode fourni par la page.
        let service = |s: Service| format!(r#"Win32_Service.Name="{}""#, s.name());
        let (path, verb, input) = match method {
            Method::Start => (
                r#"Win32_Service.Name="waptservice""#.to_owned(),
                "StartService",
                None,
            ),
            Method::Stop => (
                r#"Win32_Service.Name="waptservice""#.to_owned(),
                "StopService",
                None,
            ),
            Method::StartService(s) => (service(s), "StartService", None),
            Method::StopService(s) => (service(s), "StopService", None),
            Method::DropJob(relative) => {
                if !super::printing::job_path(relative) {
                    return Err("Travail d’impression non identifiable. Rien n’a été envoyé.".into());
                }
                return self.delete(relative);
            }
            Method::RefreshPolicies => {
                let args = self.input("Win32_Process", "Create")?;
                unsafe {
                    args.Put(
                        w!("CommandLine"),
                        0,
                        &VARIANT::from(BSTR::from("gpupdate.exe /target:computer")),
                        0,
                    )
                }
                .map_err(error)?;
                ("Win32_Process".to_owned(), "Create", Some(args))
            }
            Method::Restart(relative) => {
                if !super::network::os_path(relative) {
                    return Err(
                        "Instance Windows non identifiable. Aucun redémarrage demandé.".into(),
                    );
                }
                let args = self.input("Win32_OperatingSystem", "Win32Shutdown")?;
                unsafe {
                    args.Put(w!("Flags"), 0, &VARIANT::from(6i32), 0)
                        .map_err(error)?;
                    args.Put(w!("Reserved"), 0, &VARIANT::from(0i32), 0)
                        .map_err(error)?;
                }
                (relative.to_owned(), "Win32Shutdown", Some(args))
            }
        };
        let mut call = None;
        crate::effects::sending();
        unsafe {
            self.proxy.ExecMethod(
                &BSTR::from(path),
                &BSTR::from(verb),
                WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
                input.as_ref(),
                None,
                Some(&mut call),
            )
        }
        .map_err(|e| Self::unsent(e.code().0 as u32))?;
        let call = call.ok_or(UNCERTAIN)?;
        blanket(&call, self.cred).map_err(|_| UNCERTAIN)?;
        let reply = unsafe { call.GetResultObject(12000) }.map_err(|_| UNCERTAIN)?;
        property(&reply, "ReturnValue")
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| UNCERTAIN.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguer_authentification_droits_et_rpc() {
        for (code, part) in [
            (0x80070005, "droits WMI"),
            (0x80041003, "droits WMI"),
            (0x8007052e, "Authentification"),
            (0x800706ba, "RPC"),
            (0x80070035, "réseau"),
            (0x800705b4, "Délai"),
            (0x80040000, "CIM/DCOM"),
        ] {
            let msg = error_code(code);
            assert!(msg.contains(part));
            assert!(msg.contains(&format!("0x{code:08X}")));
        }
        assert_eq!(error_code(0x80041032), STOPPED);
    }
}

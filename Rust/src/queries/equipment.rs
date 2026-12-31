//! Derniers relevés transmis par l’agent. Aucune connexion au poste.
//! WAPT 2.6.1, server.py host_data, model.py HostAuditData.
//! setuphelpers_windows.wmi_info et dmi_info renvoient un objet par classe
//! ou une liste de tels objets si plusieurs périphériques sont présents.

use super::{addresses, decode, displayed, encoded, gib, table, Data, Reader};
use serde_json::{json, Value};
use std::borrow::Cow;

const AUDITS: usize = 512;
const GROUPS: usize = 256;
const ROWS: usize = 2048;
const INSTANCES: usize = 96;
const ENCODED_LIMIT: usize = 2 * 1024 * 1024;

// Les mêmes noms de propriétés peuvent avoir des sens différents selon
// la classe. Par exemple le numéro de série du système Windows est exclu.
type Class = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

#[rustfmt::skip]
const WMI:&[Class]=&[
    ("Win32_ComputerSystem","Ordinateur",&[
        ("Manufacturer","Constructeur"),("Model","Modèle"),("SystemType","Type"),
        ("SystemFamily","Gamme"),("SystemSKUNumber","Référence"),("TotalPhysicalMemory","Mémoire"),
        ("NumberOfProcessors","Processeurs"),("NumberOfLogicalProcessors","Processeurs logiques"),
        ("HypervisorPresent","Hyperviseur présent"),("PartOfDomain","Membre du domaine")]),
    ("Win32_ComputerSystemProduct","Produit",&[
        ("Vendor","Constructeur"),("Name","Modèle"),("Version","Version"),
        ("IdentifyingNumber","Numéro de série"),("SKUNumber","Référence")]),
    ("System_Information","Produit",&[
        ("Vendor","Constructeur"),("Name","Modèle"),("IdentifyingNumber","Numéro de série")]),
    ("Win32_BIOS","BIOS",&[
        ("Manufacturer","Constructeur"),("SMBIOSBIOSVersion","Version SMBIOS"),
        ("Version","Version"),("ReleaseDate","Publication"),("SerialNumber","Numéro de série")]),
    ("Win32_BaseBoard","Carte mère",&[
        ("Manufacturer","Constructeur"),("Product","Produit"),("Version","Version"),("SerialNumber","Numéro de série")]),
    ("Win32_SystemEnclosure","Châssis",&[
        ("Manufacturer","Constructeur"),("Model","Modèle"),("Version","Version"),("SerialNumber","Numéro de série")]),
    ("Win32_Processor","Processeur",&[
        ("Name","Modèle"),("Manufacturer","Constructeur"),("NumberOfCores","Cœurs"),
        ("NumberOfLogicalProcessors","Processeurs logiques"),("MaxClockSpeed","Fréquence maximale (MHz)"),
        ("SocketDesignation","Socket"),("VirtualizationFirmwareEnabled","Virtualisation activée")]),
    ("Win32_PhysicalMemory","Barrette mémoire",&[
        ("DeviceLocator","Emplacement"),("BankLabel","Banque"),("Capacity","Capacité"),
        ("Manufacturer","Constructeur"),("PartNumber","Référence"),("Speed","Vitesse (MT/s)"),
        ("ConfiguredClockSpeed","Fréquence configurée (MHz)")]),
    ("Win32_PhysicalMemoryArray","Emplacements mémoire",&[
        ("MemoryDevices","Emplacements"),("MaxCapacityEx","Capacité maximale (Kio)")]),
    ("Win32_Battery","Batterie",&[
        ("Name","Modèle"),("Status","État"),("DesignCapacity","Capacité nominale (mWh)"),
        ("FullChargeCapacity","Capacité à pleine charge (mWh)"),("EstimatedChargeRemaining","Charge restante (%)")]),
    ("Win32_DiskDrive","Disque physique",&[
        ("Index","Index"),("Model","Modèle"),("Manufacturer","Constructeur"),("SerialNumber","Numéro de série"),
        ("InterfaceType","Interface"),("MediaType","Type de support"),("Size","Taille"),("FirmwareRevision","Micrologiciel"),
        ("Partitions","Partitions"),("Status","État")]),
    ("Win32_LogicalDisk","Lecteur logique",&[
        ("DeviceID","Lecteur"),("FileSystem","Système de fichiers"),("Size","Taille"),("FreeSpace","Espace libre"),
        ("DriveType","Type de lecteur"),("Compressed","Compression"),("Status","État")]),
    ("Win32_Volume","Volume",&[
        ("DriveLetter","Lecteur"),("FileSystem","Système de fichiers"),("Capacity","Capacité"),
        ("FreeSpace","Espace libre"),("BootVolume","Démarrage"),("SystemVolume","Système")]),
    ("Win32_NetworkAdapter","Carte réseau",&[
        ("Name","Modèle"),("Manufacturer","Constructeur"),("AdapterType","Type"),("MACAddress","Adresse MAC"),
        ("Speed","Débit (bit/s)"),("PhysicalAdapter","Carte physique"),("NetEnabled","Activée"),("Status","État")]),
    ("Win32_NetworkAdapterConfiguration","Configuration IP",&[
        ("MACAddress","Adresse MAC"),("IPEnabled","IP activé"),("IPAddress","Adresses IP"),
        ("DefaultIPGateway","Passerelles"),("DNSServerSearchOrder","Serveurs DNS"),
        ("DHCPEnabled","DHCP activé"),("DHCPServer","Serveur DHCP")]),
    ("Win32_VideoController","Carte graphique",&[
        ("Name","Modèle"),("AdapterCompatibility","Constructeur"),("AdapterRAM","Mémoire"),
        ("DriverVersion","Pilote"),("DriverDate","Date du pilote"),("CurrentHorizontalResolution","Largeur (px)"),
        ("CurrentVerticalResolution","Hauteur (px)"),("CurrentRefreshRate","Fréquence (Hz)")]),
    ("Win32_DesktopMonitor","Écran",&[
        ("Name","Modèle"),("MonitorManufacturer","Constructeur"),("MonitorType","Type"),
        ("ScreenWidth","Largeur (px)"),("ScreenHeight","Hauteur (px)"),("Status","État")]),
    ("Win32_USBController","Contrôleur USB",&[
        ("Name","Modèle"),("Manufacturer","Constructeur"),("Status","État")]),
    ("Win32_SoundDevice","Périphérique audio",&[
        ("Name","Modèle"),("Manufacturer","Constructeur"),("Status","État")]),
    ("Win32_Printer","Imprimante",&[
        ("Name","Nom"),("DriverName","Pilote"),("Default","Par défaut"),("Network","Réseau"),
        ("Local","Locale"),("Shared","Partagée"),("WorkOffline","Hors connexion"),("Status","État")]),
    ("Win32_OperatingSystem","Système d’exploitation",&[
        ("Caption","Système"),("Version","Version"),("BuildNumber","Compilation"),
        ("OSArchitecture","Architecture"),("InstallDate","Installation"),
        ("LastBootUpTime","Dernier démarrage"),("SystemDrive","Lecteur système"),("Status","État")]),
    ("Win32_QuickFixEngineering","Correctif",&[
        ("HotFixID","Identifiant"),("Caption","Correctif"),("InstalledOn","Installation")]),
    ("Win32_PnPSignedDriver","Pilote de périphérique",&[
        ("DeviceName","Périphérique"),("DeviceClass","Classe"),("Manufacturer","Constructeur"),
        ("DriverProviderName","Éditeur"),("DriverVersion","Version"),("DriverDate","Date"),("IsSigned","Signé")]),
    ("Win32_Product","Produit installé",&[
        ("Name","Produit"),("Vendor","Éditeur"),("Version","Version"),("InstallDate","Installation")]),
];

#[rustfmt::skip]
const DMI:&[Class]=&[
    ("System_Information","Système",&[
        ("Manufacturer","Constructeur"),("Product_Name","Modèle"),("Family","Gamme"),
        ("SKU_Number","Référence"),("Version","Version"),("Serial_Number","Numéro de série")]),
    ("BIOS_Information","BIOS",&[
        ("Vendor","Constructeur"),("Version","Version"),("Release_Date","Publication"),
        ("BIOS_Revision","Révision"),("Firmware_Revision","Micrologiciel"),("ROM_Size","Taille ROM")]),
    ("Base_Board_Information","Carte mère",&[
        ("Manufacturer","Constructeur"),("Product_Name","Modèle"),("Version","Version"),("Serial_Number","Numéro de série")]),
    ("Chassis_Information","Châssis",&[
        ("Manufacturer","Constructeur"),("Type","Type"),("Version","Version"),("Serial_Number","Numéro de série")]),
    ("Processor_Information","Processeur",&[
        ("Manufacturer","Constructeur"),("Version","Modèle"),("Socket_Designation","Socket"),
        ("Family","Famille"),("Max_Speed","Fréquence maximale"),("Core_Count","Cœurs"),("Thread_Count","Threads")]),
    ("Memory_Device","Mémoire",&[
        ("Locator","Emplacement"),("Bank_Locator","Banque"),("Size","Capacité"),("Form_Factor","Format"),
        ("Type","Type"),("Speed","Vitesse"),("Manufacturer","Constructeur"),("Part_Number","Référence")]),
    ("Physical_Memory_Array","Emplacements mémoire",&[
        ("Location","Emplacement"),("Maximum_Capacity","Capacité maximale"),("Number_Of_Devices","Emplacements")]),
    ("Cache_Information","Mémoire cache",&[
        ("Socket_Designation","Emplacement"),("Installed_Size","Capacité"),("Maximum_Size","Maximum"),("Speed","Vitesse")]),
    ("Portable_Battery","Batterie",&[
        ("Manufacturer","Constructeur"),("Name","Modèle"),("Design_Capacity","Capacité nominale"),
        ("Design_Voltage","Tension nominale")]),
];

pub(super) fn plain(v: &Value) -> String {
    let s = displayed(v);
    if s.is_empty() || s.contains(['\\', '<', '>', '{', '}']) || s.contains("://") {
        return String::new();
    }
    let lower = s.to_lowercase();
    if [
        "-----begin",
        "private key",
        "authorization",
        "bearer ",
        "password",
        "mot de passe",
        "token=",
        "token:",
        "secret=",
        "secret:",
        "apikey",
        "api_key",
        "productkey",
        "product key",
        "recovery key",
        "cookie=",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
    {
        return String::new();
    }
    s
}
pub(super) fn date(v: &Value) -> String {
    let s = displayed(v);
    if (8..=40).contains(&s.len())
        && s.bytes().filter(u8::is_ascii_digit).count() >= 6
        && s.bytes()
            .all(|c| c.is_ascii_digit() || b"TtZz:/ .-+".contains(&c))
    {
        return s;
    }
    String::new()
}

fn display(section: &str, key: &str, v: &Value) -> String {
    if section == "WMI" {
        match key {
            "MACAddress" => return addresses(v, true),
            "IPAddress" | "DNSServerSearchOrder" | "DefaultIPGateway" | "DHCPServer" => {
                return addresses(v, false)
            }
            "Capacity" | "Size" | "FreeSpace" | "AdapterRAM" | "TotalPhysicalMemory" => {
                let Ok(bytes) = displayed(v).parse::<u64>() else {
                    return String::new();
                };
                return if bytes < 1_048_576 {
                    format!("{bytes} octets")
                } else if bytes < 1_073_741_824 {
                    format!("{} Mio", bytes / 1_048_576)
                } else {
                    gib(bytes)
                };
            }
            "DeviceID" | "DriveLetter" | "SystemDrive" => {
                let d = displayed(v);
                if d.len() != 2 || !d.ends_with(':') || !d.as_bytes()[0].is_ascii_alphabetic() {
                    return String::new();
                }
                return d;
            }
            "DriverDate" | "InstallDate" | "InstalledOn" | "ReleaseDate" | "LastBootUpTime" => {
                return date(v)
            }
            _ => (),
        }
    }
    match v {
        Value::Bool(true) => "Oui".into(),
        Value::Bool(false) => "Non".into(),
        _ => plain(v),
    }
}

#[derive(Default)]
struct View {
    groups: Vec<Value>,
    rows: usize,
    truncated: bool,
    malformed: bool,
}

fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    let obj = v.as_object()?;
    obj.get(key).or_else(|| {
        obj.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    })
}

// Une seule couche JSON pour les agents qui sérialisent la valeur de l'audit.
pub(super) fn payload(value: &Value) -> Result<Cow<'_, Value>, &'static str> {
    let Some(raw) = value.as_str() else {
        return Ok(Cow::Borrowed(value));
    };
    if raw.len() > ENCODED_LIMIT {
        return Err("Relevé de l’agent trop volumineux.");
    }
    serde_json::from_str(raw)
        .map(Cow::Owned)
        .map_err(|_| "Format du relevé de l’agent non reconnu.")
}

impl View {
    fn full(&self) -> bool {
        self.groups.len() >= GROUPS || self.rows >= ROWS
    }

    fn class(&mut self, section: &str, def: &Class, instances: &Value, when: &str) {
        let items = instances
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_else(|| std::slice::from_ref(instances));
        self.truncated |= items.len() > INSTANCES;
        for (i, item) in items.iter().take(INSTANCES).enumerate() {
            if self.full() {
                self.truncated = true;
                break;
            }
            let Some(properties) = item.as_object() else {
                self.malformed = true;
                continue;
            };
            if properties.len() > 512 {
                self.truncated = true;
                continue;
            }
            let mut rows = Vec::new();
            for &(key, label) in def.2 {
                let Some(v) = get(item, key) else { continue };
                if self.rows >= ROWS {
                    self.truncated = true;
                    break;
                }
                if v.as_array().is_some_and(|a| a.len() > 48)
                    || v.as_str().is_some_and(|s| s.len() > 512)
                {
                    self.truncated = true;
                    continue;
                }
                let s = display(section, key, v);
                if !s.is_empty() {
                    self.rows += 1;
                    let mut row = json!({"label":label,"value":s});
                    // L’écran écrit ces dates comme les autres. `InstalledOn` reste telle quelle : rien ne dit
                    // si le jour passe avant le mois.
                    if section == "WMI" && matches!(key, "DriverDate" | "InstallDate" | "ReleaseDate" | "LastBootUpTime") {
                        row["date"] = json!(true);
                    }
                    rows.push(row);
                }
            }
            if rows.is_empty() {
                continue;
            }
            let mut title = format!("{} · {}", def.1, def.0);
            if items.len() > 1 {
                title.push_str(&format!(" · {}", i + 1));
            }
            self.groups
                .push(json!({"section":section,"title":title,"date":when,"rows":rows}));
        }
    }

    fn audit(&mut self, row: &Value) {
        let section = row["value_section"].as_str().unwrap_or("").trim();
        let key = row["value_key"].as_str().unwrap_or("").trim();
        if section.len() > 80 || key.len() > 96 {
            return;
        }
        let section = section.to_ascii_lowercase();
        let key = key.to_ascii_lowercase();
        let (source, defs) = match (section.as_str(), key.as_str()) {
            ("host_inventory" | "wmi", "wmi" | "wmi_info") => ("WMI", WMI),
            ("host_inventory" | "dmi", "dmi" | "dmi_info") => ("DMI", DMI),
            ("host_inventory" | "wmi", k)
                if WMI.iter().any(|def| def.0.eq_ignore_ascii_case(k)) =>
            {
                ("WMI", WMI)
            }
            ("host_inventory" | "dmi", k)
                if DMI.iter().any(|def| def.0.eq_ignore_ascii_case(k)) =>
            {
                ("DMI", DMI)
            }
            _ => return,
        };
        let Ok(parsed) = payload(&row["value"]) else {
            if row["value"]
                .as_str()
                .is_some_and(|s| s.len() > ENCODED_LIMIT)
            {
                self.truncated = true;
            } else {
                self.malformed = true;
            }
            return;
        };
        let payload = parsed.as_ref();
        let when = date(&row["value_date"]);
        if let Some(def) = defs.iter().find(|def| def.0.eq_ignore_ascii_case(&key)) {
            self.class(source, def, payload, &when);
            return;
        }
        let Some(object) = payload.as_object() else {
            self.malformed = true;
            return;
        };
        if object.len() > 512 {
            self.truncated = true;
            return;
        }
        for def in defs {
            if let Some(v) = get(payload, def.0) {
                self.class(source, def, v, &when);
            }
        }
    }
}

pub(super) fn audits(reader: &mut Reader<'_>, uid: &str) -> Result<(Vec<Value>, bool), String> {
    // Le serveur 2.6.1 utilise value_section/value_key. Ses filtres data_key
    // et data_section référencent des colonnes absentes. Une seule lecture,
    // plafonnée, avec l'UUID contrôlé par Queries::details.
    let uri = format!(
        "/api/v1/host_data?uuid={}&field=audit_data&latest_only=1&limit={}",
        encoded(uid),
        AUDITS + 1
    );
    let (status, content) = reader.fetch(&uri)?;
    let result = decode(status, content)?;
    let mut records = table(result.data, Some("audit_data"))?.rows;
    let truncated = records.len() > AUDITS || result.more || result.total > records.len();
    records.truncate(AUDITS);
    for row in &records {
        // Les dictionnaires SQL de latest_only exposent host_id. Selon le
        // sérialiseur, le champ de relation peut aussi s'appeler host.
        let mut found = false;
        for key in ["host_id", "host", "uuid", "host_uuid"] {
            if let Some(id) = row.get(key) {
                if id.as_str() != Some(uid) {
                    return Err("Relevé associé à un autre poste. Actualisez le parc.".into());
                }
                found = true;
            }
        }
        if !found {
            return Err("UUID absent du relevé WAPT. Lecture annulée.".into());
        }
    }
    Ok((records, truncated))
}

pub(super) fn load(reader: &mut Reader<'_>, uid: &str) -> Data {
    let (records, truncated) = audits(reader, uid)?;
    let mut view = View {
        truncated,
        ..View::default()
    };
    for row in &records {
        view.audit(row);
    }
    if view.truncated {
        reader.warnings.push(
            "Inventaire matériel partiel. Certaines données dépassent les limites de lecture."
                .into(),
        );
    }
    if view.malformed {
        reader
            .warnings
            .push("Certains relevés WMI ou DMI ont un format non reconnu.".into());
    }
    if view.groups.is_empty() {
        reader.warnings.push(
            "Aucune donnée WMI ou DMI exploitable pour ce poste dans les relevés WAPT.".into(),
        );
    }
    let mut out = json!({"truncated":view.truncated});
    out["groups"] = Value::Array(view.groups);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queries::Queries;
    const H: &str = "W:01";
    const PRIVATE: &str = "DONNEE-NON-AUTORISEE";

    fn response(result: Value) -> Data {
        Ok(json!({"http_status":200,"content":{"success":true,"result":result,"msg":PRIVATE}}))
    }

    fn agent(records: Value) -> Data {
        let mut calls = 0;
        let output = session().run(
            &json!({"op":"agentUsers","uuid":H,
            "field":"ignored","host":"ignored","relationUsers":["ignored"]}),
            |path| {
                calls += 1;
                assert_eq!(
                    path,
                    "/api/v1/host_data?uuid=W%3A01&field=audit_data&latest_only=1&limit=513"
                );
                response(records.clone())
            },
        );
        assert_eq!(calls, 1);
        output
    }

    #[test]
    fn agent_console_is_a_separate_projection_and_checks_evidence() {
        let date = "2026-03-01T22:15:00Z";
        let system = json!({"Name":"pc1","DNSHostName":"PC1","UserName":"Ana","Owner":PRIVATE});
        let row = json!({"host_id":H,"value_section":"host_inventory","value_key":"wmi_info","value_date":date,
            "value":json!({"Win32_ComputerSystem":[system],"Win32_UserAccount":{"Name":PRIVATE}}).to_string()});
        let direct = json!({"host":H,"value_section":"WMI","value_key":"Win32_ComputerSystem","value_date":date,
            "value":{"username":"Ana","RegisteredOwner":PRIVATE}});
        let rows = json!([row, direct]);
        let answer = agent(rows.clone()).unwrap();
        assert_eq!(
            answer,
            json!({"uuid":H,"warning":"","relationUsers":[
                {"account":"Ana","login":"ana","source":"wmi","stamp":date}
            ]})
        );
        let hardware = read(rows).unwrap();
        assert!(hardware.get("relationUsers").is_none());
        assert!(!hardware.to_string().contains("Ana"));
        let unrelated = json!({"host":H,"value_section":"wmi","value_key":"Win32_UserAccount","value":{"Name":PRIVATE}});
        for records in [json!([]), json!([unrelated])] {
            let empty = agent(records).unwrap();
            assert_eq!(empty["relationUsers"], json!([]));
            assert!(!empty.to_string().contains(PRIVATE));
        }
        for (key, value) in [
            ("uuid", json!("W:02")),
            ("host", json!("W:02")),
            ("value_date", json!("2026-02-30T12:00:00Z")),
            ("value_date", json!(PRIVATE)),
            ("value", json!({"UserName":"Ana","Name":"PC2"})),
            ("value", json!({"UserName":"Ana","USERNAME":"Béa"})),
            ("value", json!([{"UserName":"Ana"},{"UserName":"Béa"}])),
            ("value", json!({"UserName":"token=non-autorise"})),
        ] {
            let mut bad = direct.clone();
            bad[key] = value;
            let error = agent(json!([bad])).unwrap_err();
            assert!(!error.contains(PRIVATE));
        }
        let mut different = direct.clone();
        different["value"]["username"] = json!("Béa");
        assert!(agent(json!([row, different])).is_err());
        assert!(agent(json!({"records":[direct],"total":2})).is_err());
        assert!(agent(Value::Array(vec![direct; AUDITS + 1])).is_err());
    }
    fn session() -> Queries {
        let mut q = Queries::default();
        q.run(&json!({"op":"connect"}), |_|response(json!([
            {"uuid":H,"computer_name":"PC1"},{"uuid":"b","computer_name":"PC2"},{"uuid":"B","computer_name":"PC3"},
            {"uuid":"x&field=configurations","computer_name":"PC4"}
        ]))).unwrap();
        q
    }
    fn read(value: Value) -> Data {
        let mut calls = 0;
        let result = session().run(
            &json!({"op":"equipment","uuid":H,"query":"IGNORER","field":"configurations"}),
            |path| {
                calls += 1;
                assert_eq!(
                    path,
                    "/api/v1/host_data?uuid=W%3A01&field=audit_data&latest_only=1&limit=513"
                );
                response(value.clone())
            },
        );
        assert_eq!(calls, 1);
        result
    }
    #[test]
    fn wmi_dmi_allowlists_and_instance_numbers() {
        let result=read(json!([
            {"host_id":H,"value_section":"host_inventory","value_key":"wmi","value_date":"2026-03-01T22:15:00Z","created_by":PRIVATE,
             "value":{
                "Win32_ComputerSystem":{"Manufacturer":"Exemple","TotalPhysicalMemory":"17179869184","UserName":PRIVATE,"Password":PRIVATE,"Model":{"name":PRIVATE}},
                "Win32_OperatingSystem":{"Caption":"Windows 11","SerialNumber":PRIVATE,"RegisteredUser":PRIVATE},
                "Win32_Printer":[{"DriverName":"Pilote A","PortName":PRIVATE},{"DriverName":"Pilote B","ShareName":PRIVATE}],
                "Win32_NetworkAdapterConfiguration":{"IPAddress":["192.0.2.1","2001:db8::1",PRIVATE],"DHCPEnabled":false,"MACAddress":"00:16:EE:DD:CC:BB"},
                "Win32_Product":{"Name":"Logiciel","Version":"1.0","InstallSource":PRIVATE,"SerialNumber":PRIVATE},
                "Win32_UserAccount":{"Name":PRIVATE,"Description":PRIVATE},
                "Win32_Service":{"Name":PRIVATE,"PathName":PRIVATE}
             }},
            {"host_id":H,"value_section":"host_inventory","value_key":"dmi","value_date":PRIVATE,"value":{
                "System_Information":{"Product_Name":"Modèle exemple","OEM_Strings":PRIVATE},
                "Memory_Device":[{"Size":"16 GB","Part_Number":"X1"},{"Size":"8 GB"}]
            }},
            {"host_id":H,"value_section":"autre","value_key":"wmi","value":{"Win32_BIOS":{"Manufacturer":PRIVATE}}}
        ])).unwrap();
        assert_eq!(result["warning"], "");
        assert_eq!(result["truncated"], false);
        assert_eq!(result.as_object().unwrap().len(), 3);
        let groups = result["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 9);
        assert_eq!(
            groups[0],
            json!({"section":"WMI","title":"Ordinateur · Win32_ComputerSystem","date":"2026-03-01T22:15:00Z",
            "rows":[{"label":"Constructeur","value":"Exemple"},{"label":"Mémoire","value":"16,0 Gio"}]})
        );
        assert_eq!(groups[6]["section"], "DMI");
        assert_eq!(groups[6]["date"], "");
        let s = result.to_string();
        for ok in [
            "Modèle exemple",
            "Pilote A",
            "Pilote B",
            "2001:db8::1",
            "192.0.2.1",
            "Logiciel",
            "16 GB",
            "8 GB",
        ] {
            assert!(s.contains(ok), "{ok}");
        }
        assert!(!s.contains(PRIVATE));
    }

    #[test]
    fn dates_wmi_signalees_sauf_les_ambigues() {
        let boot = "20260228093000.500000+060";
        let data = read(json!([{"host":H,"value_section":"WMI","value_key":"wmi","value":{
            "Win32_OperatingSystem":{"Caption":"Windows 11","LastBootUpTime":boot},
            "Win32_QuickFixEngineering":{"HotFixID":"KB0000001","InstalledOn":"10/11/2026"}}}]))
        .unwrap();
        let rows = |i: usize| data["groups"][i]["rows"].clone();
        assert_eq!(
            rows(0),
            json!([{"label":"Système","value":"Windows 11"},{"label":"Dernier démarrage","value":boot,"date":true}])
        );
        assert_eq!(
            rows(1),
            json!([{"label":"Identifiant","value":"KB0000001"},{"label":"Installation","value":"10/11/2026"}])
        );
    }

    #[test]
    fn formats_and_unknown_classes() {
        let serialized = json!({"Win32_Processor":{"Name":"CPU A","NumberOfCores":8}}).to_string();
        let data=read(json!({"columns":["host","value_section","value_key","value"],"audit_data":[
            [H,"host_inventory","WMI",serialized],
            [H,"WMI","Win32_DiskDrive",[{"Model":"Disque B","Size":"1073741824"}]],
            [H,"host_inventory","DMI","non JSON"],
            [H,"host_inventory","Win32_PnPSignedDriver",{"DeviceName":"Périphérique C","IsSigned":true,"DriverName":PRIVATE}]
        ]})).unwrap();
        let s = data.to_string();
        for ok in [
            "CPU A",
            "Disque B",
            "1,0 Gio",
            "Périphérique C",
            "Oui",
            "format non reconnu",
        ] {
            assert!(s.contains(ok), "{ok}");
        }
        assert!(!s.contains(PRIVATE));
        let none =
            read(json!([{"host":H,"value_section":"autre","value_key":"test","value":PRIVATE}]))
                .unwrap();
        assert_eq!(none["groups"], json!([]));
        assert_eq!(none["truncated"], false);
        assert_ne!(none["warning"], "");
        assert!(!none.to_string().contains(PRIVATE));
        assert_eq!(read(json!([])).unwrap()["groups"], json!([]));
    }

    #[test]
    fn rejects_wrong_machine_or_untrusted_uuid() {
        for uid in ["", "b", "B", "absent", "x&field=configurations"] {
            for op in ["equipment", "agentUsers"] {
                assert!(session()
                    .run(&json!({"op":op,"uuid":uid}), |_| panic!(
                        "requête hors périmètre"
                    ))
                    .is_err());
            }
        }
        for row in [
            json!({"host_id":PRIVATE}),
            json!({"uuid":H,"host":PRIVATE}),
            json!({"host_id":["W:01"]}),
            json!({}),
        ] {
            let e = read(json!([row])).unwrap_err();
            assert!(e.starts_with("UUID absent") || e.starts_with("Relevé associé"));
            assert!(!e.contains(PRIVATE));
        }
        let mut q = session();
        let task = json!({"op":"equipment","uuid":H});
        for status in [403, 401] {
            let e = q
                .run(&task, |_| {
                    Ok(json!({"http_status":status,"content":PRIVATE}))
                })
                .unwrap_err();
            assert!(!e.contains(PRIVATE));
        }
        assert!(q.expired());
        assert!(q.run(&task, |_| panic!("session expirée")).is_err());
    }

    #[test]
    fn bounded_and_labeled_partial() {
        let items = vec![json!({"Name":"Écran"}); INSTANCES + 1];
        let result=read(json!([{"host":H,"value_section":"wmi","value_key":"Win32_DesktopMonitor","value":items}])).unwrap();
        assert_eq!(result["groups"].as_array().unwrap().len(), INSTANCES);
        assert_eq!(result["truncated"], true);
        assert_ne!(result["warning"], "");
        let result=read(Value::Array(vec![json!({"host":H,"value_section":"dmi","value_key":"dmi","value":{"BIOS_Information":{"Version":"A"}}});AUDITS+1])).unwrap();
        assert_eq!(result["groups"].as_array().unwrap().len(), GROUPS);
        assert_eq!(result["truncated"], true);
        let result=read(json!({"total":8,"records":[{"host":H,"value_section":"WMI","value_key":"Win32_Product","value":{"Name":"test"}}]})).unwrap();
        assert_eq!(result["truncated"], true);
    }

    #[test]
    fn software_extra_fields_and_redactions() {
        let result=session().run(&json!({"op":"software","uuid":H}),|path|{
            assert_eq!(path,"/api/v1/host_data?uuid=W%3A01&field=installed_softwares&columns=id,name,version,publisher,install_date,normalized_name,package");
            response(json!([
                {"name":"Navigateur","publisher":"Éditeur","version":"2","install_date":"20260612","package":"test-navigateur","normalized_name":"Navigateur Pro",
                 "uninstall_string":PRIVATE,"install_location":PRIVATE,"key":PRIVATE,"host":PRIVATE,"software_id":PRIVATE},
                {"name":"Autre","install_date":PRIVATE,"package":"invalide/","normalized_name":{"name":PRIVATE}},
                {"name":"Test","normalized_name":"token=NON-AUTORISE"}
            ]))
        }).unwrap();
        assert_eq!(
            result["packages"][0],
            json!({"name":"Navigateur","status":"Éditeur","version":"2","date":"20260612","package":"test-navigateur","normalized":"Navigateur Pro"})
        );
        assert_eq!(
            result["packages"][1],
            json!({"name":"Autre","status":"","version":""})
        );
        assert!(!result.to_string().contains("NON-AUTORISE"));
    }
}

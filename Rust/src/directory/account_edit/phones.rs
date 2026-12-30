//! Valeurs téléphoniques supplémentaires. Une confirmation porte sur une
//! seule valeur. Ni remplacement de la liste ni effacement global en LDAP.
use super::{safe, Result, INVALID};
pub(in crate::directory) const MAX: usize = 16;
pub(super) const LIMIT: usize = MAX * 64 + (MAX - 1) * 2;

pub(crate) fn multiple(attribute: &str) -> bool {
    matches!(
        attribute,
        "otherTelephone" | "otherMobile" | "otherFacsimileTelephoneNumber"
    )
}

pub(in crate::directory) fn number(value: &str) -> bool {
    !value.is_empty()
        && value == value.trim()
        && safe(value, 64)
        && value.chars().any(|c| c.is_ascii_digit())
        && value
            .chars()
            .all(|c| c.is_ascii_digit() || " +.-()".contains(c))
}

pub(in crate::directory) fn ordered(mut numbers: Vec<&str>) -> Result<String> {
    if numbers.len() > MAX || !numbers.iter().all(|n| number(n)) {
        return Err(
            "Indiquez au plus 16 numéros de 64 caractères séparés par des points-virgules.".into(),
        );
    }
    numbers.sort_unstable();
    if numbers.windows(2).any(|p| p[0] == p[1]) {
        return Err("Un numéro figure en double dans la liste.".into());
    }
    Ok(numbers.join(" ; "))
}

pub(in crate::directory) fn canonical(input: &str) -> Result<String> {
    if input.is_empty() {
        return Ok(String::new());
    }
    ordered(input.split(';').map(str::trim).collect())
}

/// Les deux arguments ont été triés et validés lors de la préparation.
pub(in crate::directory) fn delta<'a>(
    before: &'a str,
    after: &'a str,
) -> Result<(&'a str, &'a str)> {
    let values = |s: &'a str| s.split(" ; ").filter(|s| !s.is_empty());
    let mut removed = values(before).filter(|old| !values(after).any(|new| new == *old));
    let mut added = values(after).filter(|new| !values(before).any(|old| old == *new));
    let result = (
        removed.next().unwrap_or_default(),
        added.next().unwrap_or_default(),
    );
    if removed.next().is_some() || added.next().is_some() {
        return Err(
            "Ajoutez, remplacez ou retirez un seul numéro à la fois. Conservez les autres numéros."
                .into(),
        );
    }
    if result == ("", "") {
        return Err(INVALID.into());
    }
    Ok(result)
}

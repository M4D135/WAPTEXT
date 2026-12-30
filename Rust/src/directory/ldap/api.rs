//! Point d’entrée unique vers WinLDAP. Le programme livré lie directement les
//! fonctions de Windows. Les tests lient un annuaire fictif en mémoire qui
//! reprend les mêmes signatures, sans domaine, réseau ni service.
#[cfg(test)]
#[allow(unused_imports)]
pub(super) use super::super::banc::wldap::*;
#[cfg(not(test))]
#[allow(unused_imports)]
pub(super) use windows::{
    core::{w, HSTRING, PCWSTR, PSTR, PWSTR},
    Win32::Networking::Ldap::*,
};

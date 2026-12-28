// Ce prototype a rejoint le moteur. Conserve la commande rustc --test historique.
#[path = "../../Rust/src/repair/control.rs"]
mod control;
pub use control::{change, dependencies};

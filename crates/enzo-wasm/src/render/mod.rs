//! Render do mundo a partir do snapshot.
//!
//! - [`entities`] contém animação/desenho de corpos (personagens/itens).
//! - [`skills`] contém projéteis e overlays de ataque.
//! - [`world`] orquestra o desenho.

mod background;
pub mod entities;
pub mod skills;
mod world;

pub use background::{draw_background, Background};
pub(crate) use world::interpolate_pos;
pub use world::{draw_world, RenderContext};

// Compat: reexports usados por testes/código legado.
// slime frame selection now requires entity snapshot state (dying/stun) and is exposed via entities::slime.

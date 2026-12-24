mod build;
mod grid;
mod item;
mod layer;
mod place;
mod shadow;
mod sub;
#[cfg(test)]
mod tests;

use super::icons;

pub use layer::Menu;
pub use shadow::{box_shadow, shadow_reach};
pub use sub::{Submenu, Swatch};

#[derive(Debug)]
pub enum MenuChoice {
    Item(usize),
    Hover(usize),
    Sub(usize, usize),
    Dismissed,
}

pub struct Entry<'a> {
    pub label: &'a str,
    pub icon: Option<icons::Icon>,
    pub disabled: bool,
    pub divided: bool,
}

pub type Row<G> = ((String, icons::Icon), bool, G);

impl Entry<'_> {
    pub fn grouped<G: PartialEq>(rows: &[Row<G>]) -> Vec<Entry<'_>> {
        let divided = |at: usize| at > 0 && rows[at - 1].2 != rows[at].2;
        rows.iter().enumerate().map(|(at, ((label, icon), disabled, _))| Entry { label, icon: Some(*icon), disabled: *disabled, divided: divided(at) }).collect()
    }
}

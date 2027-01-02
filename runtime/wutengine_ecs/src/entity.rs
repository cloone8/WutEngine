//! ECS Entity traits, functions and types

use core::fmt;
use core::fmt::Display;
use core::fmt::Formatter;

/// Handle to an entity in the WutEngine world
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entity(pub(crate) hecs::Entity);

impl Display for Entity {
    #[inline]
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.0.to_bits().fmt(f)
    }
}

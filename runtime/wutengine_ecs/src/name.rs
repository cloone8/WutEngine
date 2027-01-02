//! Built-in entity name component

use core::fmt;
use core::fmt::Display;
use core::fmt::Formatter;

use crate::component::Component;

/// The name of an [`Entity`](crate::entity::Entity)
#[derive(Debug, Clone)]
pub struct EntityName(pub(crate) String);

impl EntityName {
    /// Create a new [`EntityName`]
    #[inline]
    #[must_use]
    pub fn new(name: String) -> Self {
        Self(name)
    }

    /// Gets this name as a [str]
    #[inline]
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl Display for EntityName {
    #[inline]
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(f)
    }
}

impl AsRef<str> for EntityName {
    #[inline]
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl<T> From<T> for EntityName
where
    T: Into<String>,
{
    #[inline]
    fn from(value: T) -> Self {
        EntityName::new(value.into())
    }
}

impl Component for EntityName {}

//! ECS Component traits, functions and types

/// A trait for a type that can be used as a component within the WutEngine ECS world
pub trait Component: Send + Sync + 'static {}

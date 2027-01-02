//! ECS Entity traits, functions and types

use core::fmt;
use core::fmt::Display;
use core::fmt::Formatter;
use core::mem;

use wutengine_log as log;
use wutengine_sync::thread_context;

use crate::EntityName;
use crate::component::Component;
use crate::queue::NewComponent;
use crate::queue::RemoveComponent;
use crate::queue::WorldCommand;
use crate::try_world;
use crate::world;
use crate::world_queue;

/// Handle to an entity in the WutEngine world
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entity(pub(crate) hecs::Entity);

impl Display for Entity {
    #[inline]
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.0.to_bits().fmt(f)
    }
}

impl Entity {
    /// An invalid entity
    pub const INVALID: Self = Entity(hecs::Entity::DANGLING);

    /// Returns whether this entity is the [invalid entity](Self::INVALID)
    #[inline]
    #[must_use]
    pub const fn is_invalid(self) -> bool {
        Self::INVALID.0.to_bits().get() == self.0.to_bits().get()
    }

    /// Returns whether this entity is a valid one
    #[inline]
    #[must_use]
    pub const fn is_valid(self) -> bool {
        !self.is_invalid()
    }

    /// Queues a new entity for spawning with the given name.
    ///
    /// When spawning entities on the main thread _during world command processing_, this will
    /// return the [invalid entity](Self::INVALID), as attempting an actual spawn would deadlock.
    /// This should not occur except when spawning entities from a [`Drop`] handler.
    pub fn spawn(name: impl Into<EntityName>) -> Self {
        let name = name.into();

        let world = if let Some(w) = try_world() {
            w
        } else {
            if thread_context::in_main_context() {
                // This would have been a deadlock, because only the main
                // thread (that we're currently on) can hold the write lock.
                log::error!("Deadlock in ECS world access detected, refusing to spawn entity");
                return Entity::INVALID;
            }

            // Any other thread: Just wait
            world()
        };

        let reserved_entity = world.reserve_entity();

        mem::drop(world); // Releases the lock ASAP

        let entity = Entity(reserved_entity);

        log::trace!("Spawning new entity {entity} with name {}", name.as_str());

        let world_queue = world_queue();

        world_queue.send(WorldCommand::AddComponent(
            entity,
            NewComponent::create(name),
        ));

        entity
    }

    /// Queues the addition of a new component onto this entity
    #[allow(clippy::return_self_not_must_use, reason = "Not needed")]
    pub fn add_component<T: Component>(self, component: T) -> Self {
        world_queue().send(WorldCommand::AddComponent(
            self,
            NewComponent::create(component),
        ));

        self
    }

    /// Queues the removal of a component type from this entity
    #[allow(
        clippy::return_self_not_must_use,
        clippy::must_use_candidate,
        reason = "Not needed"
    )]
    pub fn remove_component<T: Component>(self) -> Self {
        world_queue().send(WorldCommand::RemoveComponent(
            self,
            RemoveComponent::create::<T>(),
        ));

        self
    }

    /// Same as [`Self::remove_component`], but taken from a value, which might be easier
    /// to program with
    #[inline]
    #[allow(clippy::return_self_not_must_use, reason = "Not needed")]
    pub fn remove_component_val<T: Component>(self, component: &T) -> Self {
        _ = component;

        self.remove_component::<T>()
    }

    /// Queues the destruction of this entity
    pub fn destroy(self) {
        world_queue().send(WorldCommand::DestroyEntity(self));
    }
}

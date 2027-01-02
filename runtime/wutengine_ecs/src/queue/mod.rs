//! The world queue and its commands

use core::any;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;

use hecs::EntityBuilder;
use wutengine_log as log;
use wutengine_sync::Mutex;

use crate::component::Component;
use crate::entity::Entity;

#[cfg(test)]
mod test;

/// A deferred command queue for the global ECS world
#[derive(Debug)]
pub(crate) struct WorldQueue {
    /// Sender
    send: Sender<WorldCommand>,

    /// Receiver
    recv: Mutex<Receiver<WorldCommand>>,
}

impl WorldQueue {
    /// Creates a new [`WorldQueue`]
    pub(crate) fn new() -> Self {
        let (send, recv) = mpsc::channel::<WorldCommand>();

        Self {
            send,
            recv: Mutex::new(recv),
        }
    }

    /// Sends a world command
    pub(crate) fn send(&self, command: WorldCommand) {
        if self.send.send(command).is_err() {
            log::error!("WorldQueue missing, skipping command. Internal engine error");
        }
    }

    /// Applies all currently queued world commands to `world`
    pub(crate) fn apply_commands(&self, world: &mut hecs::World) {
        {
            profiling::scope!("Flush world");
            world.flush();
        }

        let recv = self.recv.lock();

        // Used so that consecutive component additions can be merged
        let mut pending_adds: Option<Entity> = None;
        let mut builder = EntityBuilder::new();

        for command in recv.try_iter() {
            command.apply(world, &mut builder, &mut pending_adds);
        }

        if let Some(pending_adds) = pending_adds.take() {
            insert_into_world(world, pending_adds, &mut builder);
        }
    }
}

fn insert_into_world(world: &mut hecs::World, entity: Entity, builder: &mut EntityBuilder) {
    if world.insert(entity.0, builder.build()).is_err() {
        log::debug!("Could not add components to entity {entity} because the entity did not exist");
    }
}

/// A deferred command to be executed onto the global ECS world later
#[derive(derive_more::Debug)]
pub(crate) enum WorldCommand {
    /// Adds a component to an entity
    AddComponent(Entity, NewComponent),

    /// Removes a component to an entity
    RemoveComponent(Entity, RemoveComponent),

    /// Destroys the given entity
    DestroyEntity(Entity),
}

/// Helper containing the data for adding a new component to an entity. See [`NewComponent::create`]
#[derive(derive_more::Debug)]
pub(crate) struct NewComponent {
    #[debug(skip)]
    add_fn: Box<dyn FnOnce(&mut hecs::EntityBuilder) + Send>,
}

impl NewComponent {
    /// Create a new [`NewComponent`] command
    pub(crate) fn create<T: Component>(val: T) -> Self {
        Self {
            add_fn: Box::new(|builder| {
                builder.add(val);
            }),
        }
    }
}

type RemoveCallback =
    Box<dyn FnOnce(Entity, &mut hecs::World) -> Result<(), hecs::ComponentError> + Send>;

/// Helper containing the data for removing a component to an entity. See [`RemoveComponent::create`]
#[derive(derive_more::Debug)]
pub(crate) struct RemoveComponent {
    type_name: &'static str,

    #[debug(skip)]
    remove_fn: RemoveCallback,
}

impl RemoveComponent {
    /// Create a new [`RemoveComponent`] command
    pub(crate) fn create<T: Component>() -> Self {
        Self {
            type_name: any::type_name::<T>(),
            remove_fn: Box::new(|entity, world| world.remove_one::<T>(entity.0).map(|_| ())),
        }
    }
}

impl WorldCommand {
    fn apply(
        self,
        world: &mut hecs::World,
        entity_builder: &mut EntityBuilder,
        pending_adds: &mut Option<Entity>,
    ) {
        // Anything other than a new component on the same entity as the previous command
        // requires us to apply the queued additions
        let should_flush = pending_adds
            .take()
            .filter(|pending| !matches!(&self, Self::AddComponent(entity, _) if entity == pending));

        if let Some(to_flush) = should_flush {
            insert_into_world(world, to_flush, entity_builder);
        }

        match self {
            Self::AddComponent(entity, component) => {
                profiling::scope!("AddComponent");

                (component.add_fn)(entity_builder);

                *pending_adds = Some(entity);
            }
            Self::RemoveComponent(entity, component) => {
                profiling::scope!("RemoveComponent");

                if let Err(e) = (component.remove_fn)(entity, world) {
                    match e {
                        hecs::ComponentError::NoSuchEntity => {
                            log::error!(
                                "Failed to remove component of type {} from entity {entity} because the entity does not exist",
                                component.type_name
                            );
                        }
                        hecs::ComponentError::MissingComponent(_) => {
                            log::debug!(
                                "Did not remove component of type {} from entity {entity} because the entity did not have that component",
                                component.type_name
                            );
                        }
                    }
                }
            }
            Self::DestroyEntity(entity) => {
                profiling::scope!("DestroyEntity");

                if world.despawn(entity.0).is_ok() {
                    log::debug!("Despawned entity {entity}");
                }
            }
        }
    }
}

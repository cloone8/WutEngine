#![doc = include_str!("../README.md")]

pub mod component;
pub mod entity;
mod name;
mod queryable;
pub(crate) mod queue;
pub mod system;

use std::sync::OnceLock;
use std::sync::RwLockReadGuard;
use std::sync::RwLockWriteGuard;

pub use name::*;
pub use queryable::*;
use wutengine_log as log;
use wutengine_sync::RwLock;
use wutengine_sync::thread_context;

use crate::queue::WorldQueue;

/// The global ECS world
static WORLD: OnceLock<RwLock<hecs::World>> = OnceLock::new();

/// Deferred command queue for the global ECS world
static WORLD_QUEUE: OnceLock<WorldQueue> = OnceLock::new();

/// Returns a lock guard that wraps the global ECS world
#[inline]
fn world() -> RwLockReadGuard<'static, hecs::World> {
    WORLD.get().expect("World not yet initialized. You can only access the world beginning in the 'Started' hook.").read()
}

/// Returns a lock guard that wraps the global ECS world, if the ECS world is not already locked for
/// write access
#[inline]
fn try_world() -> Option<RwLockReadGuard<'static, hecs::World>> {
    WORLD.get().expect("World not yet initialized. You can only access the world beginning in the 'Started' hook.").try_read()
}

/// Returns a lock guard that wraps the global ECS world mutably
#[inline]
fn world_mut() -> RwLockWriteGuard<'static, hecs::World> {
    thread_context::assert_main_context();

    WORLD.get().expect("World not yet initialized. You can only access the world beginning in the 'Started' hook.").write()
}

/// Returns the global [`WorldQueue`]
#[inline]
fn world_queue() -> &'static WorldQueue {
    WORLD_QUEUE.get().expect("World queue not yet initialized. You can only access the world beginning in the 'Started' hook.")
}

/// Initialize the global ECS world
#[doc(hidden)]
pub fn init() {
    log::debug!("Initializing ECS world");

    let ok = WORLD.set(RwLock::new(hecs::World::new())).is_ok();
    assert!(ok, "ECS World already initialized");

    let ok = WORLD_QUEUE.set(WorldQueue::new()).is_ok();
    assert!(ok, "ECS WorldQueue already initialized");
}

#[doc(hidden)]
pub fn process_world_queue() {
    profiling::function_scope!();

    thread_context::assert_main_context();

    log::trace!("Processing world queue");

    world_queue().apply_commands(&mut world_mut());
}

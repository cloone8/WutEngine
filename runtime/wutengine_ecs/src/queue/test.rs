use super::NewComponent;
use super::RemoveComponent;
use super::WorldCommand;
use super::WorldQueue;
use crate::component::Component;
use crate::entity::Entity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CompA(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CompB(u32);

impl Component for CompA {}
impl Component for CompB {}

/// A world and queue of its own for each test, so tests don't share the global ones
struct TestWorld {
    world: hecs::World,
    queue: WorldQueue,
}

impl TestWorld {
    fn new() -> Self {
        Self {
            world: hecs::World::new(),
            queue: WorldQueue::new(),
        }
    }

    /// Reserves an entity, as [`Entity::spawn`] does, but without giving it a name
    fn spawn(&self) -> Entity {
        Entity(self.world.reserve_entity())
    }

    fn add<T: Component>(&self, entity: Entity, component: T) {
        self.queue.send(WorldCommand::AddComponent(
            entity,
            NewComponent::create(component),
        ));
    }

    fn remove<T: Component>(&self, entity: Entity) {
        self.queue.send(WorldCommand::RemoveComponent(
            entity,
            RemoveComponent::create::<T>(),
        ));
    }

    fn destroy(&self, entity: Entity) {
        self.queue.send(WorldCommand::DestroyEntity(entity));
    }

    fn apply(&mut self) {
        self.queue.apply_commands(&mut self.world);
    }

    fn exists(&self, entity: Entity) -> bool {
        self.world.contains(entity.0)
    }

    /// Asserts that `entity` exists, and has exactly the given test components
    #[track_caller]
    fn assert_components(&self, entity: Entity, a: Option<CompA>, b: Option<CompB>) {
        assert!(self.exists(entity), "Entity {entity} does not exist");

        let actual_a = self.world.get::<&CompA>(entity.0).ok().map(|comp| *comp);
        let actual_b = self.world.get::<&CompB>(entity.0).ok().map(|comp| *comp);

        assert_eq!((a, b), (actual_a, actual_b), "Wrong components on {entity}");
    }
}

/// The additions for the last entity in the queue have no command after them
#[test]
fn test_single_entity_keeps_components() {
    let mut test = TestWorld::new();

    let entity = test.spawn();
    test.add(entity, CompA(1));
    test.add(entity, CompB(2));
    test.apply();

    test.assert_components(entity, Some(CompA(1)), Some(CompB(2)));
}

#[test]
fn test_components_stay_on_their_own_entity() {
    let mut test = TestWorld::new();

    let first = test.spawn();
    let second = test.spawn();
    test.add(first, CompA(1));
    test.add(second, CompA(2));
    test.add(first, CompB(3));
    test.apply();

    test.assert_components(first, Some(CompA(1)), Some(CompB(3)));
    test.assert_components(second, Some(CompA(2)), None);
}

#[test]
fn test_add_and_remove_apply_in_call_order() {
    let mut test = TestWorld::new();

    let removed = test.spawn();
    test.add(removed, CompA(1));
    test.add(removed, CompB(2));
    test.remove::<CompA>(removed);

    let readded = test.spawn();
    test.add(readded, CompA(3));
    test.remove::<CompA>(readded);
    test.add(readded, CompA(4));

    test.apply();

    test.assert_components(removed, None, Some(CompB(2)));
    test.assert_components(readded, Some(CompA(4)), None);
}

#[test]
fn test_last_addition_of_a_type_wins() {
    let mut test = TestWorld::new();

    let entity = test.spawn();
    test.add(entity, CompA(1));
    test.add(entity, CompA(2));
    test.apply();

    test.assert_components(entity, Some(CompA(2)), None);
}

/// Commands for a destroyed entity are skipped, and don't affect the commands after them
#[test]
fn test_destroy() {
    let mut test = TestWorld::new();

    let destroyed = test.spawn();
    test.add(destroyed, CompA(1));
    test.destroy(destroyed);
    test.destroy(destroyed);
    test.add(destroyed, CompB(2));
    test.remove::<CompA>(destroyed);

    let other = test.spawn();
    test.add(other, CompA(3));

    test.apply();

    assert!(!test.exists(destroyed), "Entity should be destroyed");
    test.assert_components(other, Some(CompA(3)), None);
}

/// Without merging, the entity would also pass through an archetype with only the first component
#[test]
fn test_consecutive_additions_are_merged() {
    let mut test = TestWorld::new();
    let num_before = test.world.archetypes().len();

    let entity = test.spawn();
    test.add(entity, CompA(1));
    test.add(entity, CompB(2));
    test.apply();

    let num_added = test.world.archetypes().len() - num_before;

    assert_eq!(1, num_added, "Should be inserted into one new archetype");
}

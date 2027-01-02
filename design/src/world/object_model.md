# Object model

How game objects exist in WutEngine: one ECS world underneath, seen as objects by the editor and scripts, with a
transform hierarchy, stable identity and fixed rules for creation and destruction.

## One world, two views

- **Underneath: an ECS.** Entities are IDs with a generation, so they are weak references: a destroyed target is
  detectable. Components are plain data; Rust systems run over declared queries
  ([Time and the frame](../core/frame.md)).
  Engine subsystems (physics, rendering, audio) keep their own data-oriented storage behind proxy components.
- **The editor and scripts see objects.** In the editor an entity looks like a GameObject: a name, a transform, a
  parent and children, a list of components. Script components are classes with exported properties
  ([Reflection](reflection.md)) and per-object callbacks (`update`, `onCollision`), run sequentially on the script
  thread with immediate semantics, reaching other entities through entity references
  ([Script API](../scripting/api.md)).
- Why: pure ECS for everyone is unfamiliar to non-programmers ("where does my script go?"), while object-only engines
  keep gameplay on the main thread and later add ECS-like layers for performance, ending up with two worlds to sync.
  Here it is one world, so there's nothing to sync.
- **No engine-provided gameplay framework** (game modes, player controllers): game flow is left to each game. Global
  entities without a transform (below) cover "GameManager"-type objects.

## The ECS crate: hecs, behind the engine's own API

The ECS underneath is the `hecs` crate, wrapped in WutEngine's own API.

Why hecs:

- **Deterministic query order** (archetypes in creation order), the same natively and on wasm
  ([parallel equals sequential](../core/frame.md#parallel-equals-sequential)).
- **Safe parallel queries from `&World`,** so the engine's own scheduler needs no `unsafe`.
- **Small, with no scheduler, resources or events of its own.**

What the engine builds on top:

- per-system access lists from its own system declarations (the [Rust scheduling](../core/frame.md#rust-scheduling)
  model);
- changed-component tracking;
- type-erased component access through registered functions;
- the transform hierarchy.

**hecs isn't part of the public API:** games use the engine's own entity, component and query types. The query type maps
to a hecs query and reports which components it reads and writes, for the scheduler. Why: hecs can then be restricted or
replaced without breaking games, the engine can refuse a query that writes engine-owned data (world transforms), and
hecs's own way to report a query's access is a hidden detail of that crate.

## Entities and components

- **One component per type per entity.** For scripts: one instance of each script class per entity; different script
  classes on one entity are fine; multiples go on child entities. Why: several of one type has complex implications
  for little gain.
- **A component type implements the engine's `Component` trait explicitly,** and can bring the systems it always needs.
- **Components are registered explicitly in the game's entry point,** which also adds their systems, in that order; the
  engine registers its own. Why: a component's systems stay next to it in the code, without the hidden part. The old
  engine added them when the component was first used, so their order depended on what spawned first.
  Adding a component whose type isn't registered logs an error once per type. Why: its systems would otherwise silently
  never run.
- **Every entity has a display name,** given when it is spawned: a plain string for the editor and logs, never an
  identity. Its component isn't called `Name`, which is the hashed identifier
  ([Conventions and names](../core/conventions.md#names)).
- **Every scene entity has a transform and a place in the hierarchy.** Why: the editor, scene instances and origin
  shifting need it.
- **Entities without a transform** are allowed, for "GameManager"-type objects. The editor shows them in a separate
  list next to the hierarchy, with components and scripts but no transform, parent or children. Two lifetimes:
  - **per scene:** saved in and loaded with a scene, owned by the root of their scene or scene instance
    ([Scenes](scenes.md));
  - **global:** a project-level list, created when the game starts, before the start scene is loaded, and surviving
    scene changes.
- **Identity:** a UUID per entity in scene files; the runtime ID is separate and chosen for speed. While loading, a
  UUID-to-runtime-ID table resolves references ([Assets and project files](assets.md)). Overrides on scene instances
  are keyed by stable IDs (a scene property's ID), never by array index ([Scenes](scenes.md)).

## Transform propagation

Each entity has a local transform (relative to its parent) and a world transform, **as separate component types; only
propagation writes the world one.** Why: access is tracked per type, so systems writing local transforms and systems
reading world transforms can share a group. A system that queries the world transform for writing is an error.

- **Scripts: computed when read.** A world-transform read computes what's needed and caches it, so scripts always see
  correct world transforms. Why: scripts run sequentially while no Rust systems run, so this is safe and cheaper than
  updating all descendants on every write.
- **Rust systems and the engine: one parallel pass over dirty subtrees** at each phase boundary, and at least before
  physics and before rendering. Within a phase, Rust systems see world transforms as of the start of the phase.
  Why: if every transform write updated all descendants, transform-writing and world-reading systems could never run
  in parallel.

## Creation and destruction

- **Scripts: immediate,** since they run one at a time.
- **Rust systems: queued as commands, applied right after the group of systems that issued them,** so the next group
  already sees the change. Why: applying them only at the end of the frame causes off-by-one-frame bugs. A system that
  must see another's commands declares that it runs after it ([Rust scheduling](../core/frame.md#rust-scheduling)).
- **The Rust API is plain calls on an entity, from anywhere:** spawn an entity with a name, add or remove a component,
  destroy it. They need no command parameter and also work in hooks such as Started, whose commands are applied before
  the first frame. Why: it matches the engine's other plain functions, and it worked well in the old engine. Reading and
  writing component data stays with declared queries.
- **A spawn returns a usable entity ID at once,** so code can add components to the new entity or store its ID; queries
  find it once the commands are applied. A spawn and the components added with it are inserted together, so a new entity
  doesn't move through one archetype per component.
- **Commands from systems are applied in one order:** system registration order, then the order a per-entity system
  visits its entities, then call order. Never grouped by kind (the old engine applied every add before every destroy).
- **Entity IDs are allocated in the same order on every run** for spawns from systems and hooks, also once systems run
  in parallel. Why: the engine sorts by entity ID where it needs a fixed order ([Physics](../systems/physics.md)), so
  IDs that depend on thread timing would break
  [parallel equals sequential](../core/frame.md#parallel-equals-sequential).
- **Destroying an entity destroys its descendants,** and parents change only through commands; systems can read the
  hierarchy, not write it. Why: a parent and its list of children must always agree.

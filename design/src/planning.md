# Planning

The order to build the engine in, from an empty workspace to jam-ready and beyond. Read it top to bottom: each step
says what to build, which chapters it implements, the demos that show it working, and when it is done. A step may
start before the previous one is complete when it doesn't depend on it.

Each step lists the [open questions](open.md) to settle in it, so they're decided when they become relevant.

Some orderings are decided and marked **Fixed**. The rest is a proposed order around them: change it freely, as with
any decision in this book.

Fixed orderings that run through several steps:
- **The web is a first-class target from the start.** Proposed on top of that: every step is done when it works in
  a browser too, not only on desktop. Why: jam games are mostly played in the browser, and web constraints (no
  threads, no blocking, grow-only memory) are expensive to retrofit.
- **Debugging basics early,** because they help build everything else ([Profiling and debugging
  tools](editor/debug_tools.md)). Before the first room that means logging, profiling scopes with puffin's external
  viewer, debug labels and debug lines; the overlay and the console follow right after it (step 10).
- **The renderer follows its feature order,** steps 0 to 8 ([Renderer](rendering/README.md)). The first game sets
  what comes first; 2D comes in early, as small additions next to the 3D work. The first room comes before feature
  step 0, on one built-in unlit pass (step 5).
- **Stand-in crates may ship.** Replacing a stand-in with an own version is learning work, scheduled by interest. It
  holds up neither the first game nor 1.0 ([Why the engine exists](goals/why.md)).

## What comes before the first room

Steps 3 to 7 build only what the first room (step 8) needs. Decided 2027-01-01. Why: the steps before it used to build
most systems in their full form, which put the first playable thing far away; afterwards, each system is built with a
real game to test it on, and the room is ported onto it.

- **The test:** if the room doesn't need it, and adding it later doesn't mean rewriting game code, it comes after the
  room.
- **Kept early because retrofitting is expensive:** systems with declared data access, commands applied per group,
  separate local and world transforms, the `WorldPos` type, loading through tasks, a renderer that never reads the
  ECS, and the web working in every step.
- **Accepted costs:** the room is ported several times, and until the overlay exists (step 10) the web has no
  profiler or stats.

## Demos

Every step is cut into checkpoints, and each checkpoint ends in a demo: a small program that shows the new work
running. Proposed. Why: months of engine code with nothing to run hide mistakes until they are expensive, and are
less fun.

- **A demo is a program in the repository's `demos/` folder,** run with one `cargo xtask` command on desktop, or
  built and served locally for a browser with a flag. On the web, log output is the browser console.
- **A step's demos are listed in the order they are built:** each checkpoint builds on the ones before it, so the
  list is also the order of implementation within the step.
- **A checkpoint is done when its demo runs on desktop and in a browser,** like the step it belongs to, except
  where the feature doesn't exist on the web (more windows, headless, the CLI tools, the editor).
- **Demos that fail on purpose** (a crash, a broken script) do it only when a demo setting asks, so the smoke run
  below stays clean.
- **Demos are kept working:** a step that breaks an earlier demo fixes it. From step 9 on, one `cargo xtask` command
  runs every demo on desktop for a few frames, failing on a crash or a non-zero exit code, so the demos are the
  engine's smoke tests. Until then they are run by hand.
  A strict mode where a logged error also fails the run is deferred ([Error handling](core/errors.md)).
- **Pure logic is checked by unit tests instead** (the math types, `WorldPos`, chunked reductions, reflection
  round-trips), since there is no engine in tests ([Lifecycle and memory](core/lifecycle.md)).
- **Demos grow into each other:** the window demo becomes the frame demo, the world becomes cubes, the cubes load a
  model, and from step 8 on the first room is the shared test case, ported onto each new system.

## 1. Workspace

- The cargo workspace at version 0.7.0, MPL-2.0, Rust 1.100 or later pinned, strict workspace lints, the formatter
  and clippy configuration, `.gitignore`, and `cargo xtask` as the internal build tool ([Principles and
  constraints](goals/principles.md), [Building and shipping](editor/shipping.md)).
- `cargo xtask` commands to run a demo on desktop and to build and serve it for a browser.
- Logging, and profiling scopes in the code from the first crate. The scopes record nothing yet: collecting them
  (puffin) and viewing them come with the frame loop in step 3. Why: a profiler shows time over frames, and nothing
  runs frames before step 3.

Demos:
1. `hello` writes log lines at each level: to the terminal and the log file on desktop, to the browser console on
   the web. Its profiler scopes compile on both targets.

Done when an empty engine crate builds for desktop and `wasm32-unknown-unknown`, clippy is clean, and `hello` runs on
both.

## 2. Start-up, a window, shut-down

The first pixels: kept small on purpose. Configuration (step 9), the crash message (step 18) and the rest of the API
for more windows (step 19) come later.

- Start-up as a synchronous part, the main window, then one `async` function; a static per service; the winit 0.31
  event loop; on the web, a canvas and the loader library's start function ([Lifecycle and
  memory](core/lifecycle.md), [Building and shipping](editor/shipping.md)).
- **A minimal start-up driver:** built as the main-thread executor, without a public API. Start-up's async part is
  its first task, polled in `about_to_wait` and woken through winit's `EventLoopProxy::wake_up` on desktop and the
  web; a headless run blocks on it. Why: getting the GPU is a promise on the web, so start-up needs a driver before
  the job system exists; step 6 adds the executor's public API (`run_async`, `Task<T>`) without changing the
  start-up function.
- The `#[wutengine::main]` entry point, in the engine's first proc-macro crate, generating each target's `main`
  ([Lifecycle and memory](core/lifecycle.md)).
- **The main window, on internals built for several,** proposed: the main window with default settings,
  `Window::main()`, the `Window` handle, events routed and a surface held per window following `can_create_surfaces`
  and `destroy_surfaces`, and closing the main window quits. On the web the canvas is the window
  ([Windowing and display](systems/windowing.md)). Why: one window or several changes how events are routed, how
  surfaces are held and how a frame renders, so single-window internals aren't written first.
- **`Window::create` and `Window::close` are public from this step on,** since the internals they need are already
  here. The main window's settings from the configuration come in step 9, the rest of the API for more windows (the
  `ready()` task, the web's error for a second window) and its demo in step 19.
- **The GPU device, and each window's surface cleared to a colour,** proposed: the device with every available
  feature, checked at runtime. It is the first piece of renderer step 0, pulled forward so there are pixels early; the
  renderer's feature order is unchanged ([Renderer](rendering/README.md)).
- Shut-down as flush and exit, quit requested and quitting, and `panic = "abort"` with a panic hook ([Lifecycle and
  memory](core/lifecycle.md)). `fatal_error` is in from this step on, without the crash message (step 18): a failed
  start-up goes through it, logging and quitting with an error code.
- Headless as an additive build feature. **Fixed:** from the start ([Lifecycle and memory](core/lifecycle.md)).

Demos:
1. A window opens, cleared to a colour, and closes cleanly; the log shows the start-up order and the flush.
2. The headless build starts, logs and quits.

Done when a window opens, is cleared and closes cleanly on desktop and in a browser, and the headless build starts
and quits.

## 3. Time and frame pacing

- The frame's phases, the fixed-update loop with the 0.25 s clamp, pause and time scale ([Time and the
  frame](core/frame.md)). Frame timing: **Fixed:** the raw measured delta first; snapping and presentation timestamps
  come later (steps 20 and Later).
- Frame pacing: simulation once per frame and every window rendered, each surface acquired at the end of the frame,
  and the frame limiter ([Time and the frame](core/frame.md)). Logic-only frames while the main window can't present
  wait for step 9: until then the game may stop while minimized (it does on Wayland), and the clamp limits the jump in
  game time afterwards. **The windowed build keeps its hardcoded 120 fps test cap until then.** Why: where a minimized
  window doesn't block, a loop without a cap could spin.
- The puffin backend for the profiling scopes, viewed in puffin's external viewer on desktop ([Profiling and debugging
  tools](editor/debug_tools.md)).
- **Command-line arguments,** registered by the engine and the game and parsed at start-up. Built here, ahead of the
  configuration that adds its layer to them in step 9 ([Configuration](core/configuration.md#the-command-line)).
- **A stand-in update hook,** hidden from the documentation: game code run once per frame in the update phase, for
  this step's demo. Step 4 removes it. Why: nothing else runs game code each frame before systems exist, and pulling
  systems forward would mean designing their registration before their data access. One hook only: fixed steps can
  be counted with `fixed_step_num()`.

Demos:
1. The window's colour pulses with `time()`; a log line each second shows the frame rate and the fixed steps (about
   60); pause and time scale work from code. On desktop, puffin's external viewer shows the frames.

Done when the game loop runs at a steady pace on desktop and the web, with time controlled from code.

## 4. The world in Rust

- The conventions' math types (`Color` is in since step 2), and the `WorldPos` type, f32 only for now. Here rather than
  earlier because the transform hierarchy is their first user. The wrapper comes now so that the f64 build switch
  (step 21) doesn't touch game code ([Conventions and names](core/conventions.md), [Game size and
  precision](goals/game_size.md)).
- The object model on hecs: entities, components, and systems with declared access, registered explicitly ([Object
  model](world/object_model.md), [Time and the frame](core/frame.md)). The API follows the old engine's: plain calls on
  an entity, per-entity systems, and components that bring their systems. New next to it: systems over whole queries,
  removing components, and explicit component registration. Component UUIDs come with reflection (step 9), their first
  user.
- **The scheduler on one thread,** proposed: systems are put into groups by their declared access and commands are
  applied after each group, as the design has it, but a group's systems run one after another. Step 10 runs them in
  parallel. Why the groups now: they decide when a command's effect becomes visible, so adding them later could change
  how a game behaves. Running after an earlier system is in from this step on, for the same reason.
- **The "runs while paused" flag on systems** ([Time and the frame](core/frame.md#time-rules)). Why now: the `window`
  demo unpauses itself from its per-frame code, which would otherwise never run again once paused.
- The transform hierarchy and its propagation pass, with local and world transforms; transform-less entities ([Object
  model](world/object_model.md)).
- **Remove step 3's stand-in update hook,** porting the demos that use it to systems. Why: per-frame game code runs
  in systems, and the hook was only there until they existed.
- **Open questions settled in this step** ([Open questions](open.md), marked step 4): a new entity's world
  transform before propagation, what changing a parent keeps, and the type of a local position.

Demos:
1. Entities are spawned and despawned through commands, with their counts logged. The `window` demo runs on systems.
2. Several systems move a hierarchy of entities, and the demo logs a hash of every world transform after a set number
   of fixed steps: the same hash on every run. Step 10 uses it to check the parallel scheduler.

Done when Rust systems move a hierarchy of entities on desktop and the web.

## 5. First rendering

Only what the room draws, before the renderer's feature step 0. Decided 2027-01-01. Why: the room needs one shader and
one pass, while the shader compiler and the full render graph get their first real users with the PSX look (step 15).

- **One built-in unlit pass, straight to the main window's surface** (other windows are only cleared): meshes with a
  colour and a texture, depth-tested, the shader encoding to sRGB itself. The HDR target and the output pass come in
  step 15; unlit colours look the same without them.
- **Meshes and textures created from data in Rust,** and a material that is a colour and an optional texture. Games
  can't write shaders yet.
- **Render passes never read the ECS:** before rendering, the renderer copies what it draws into its own scene data. It
  copies everything each frame; step 15 makes that scene retained and applies only what changed ([Renderer
  architecture](rendering/architecture.md)).
- The camera component with a perspective projection, drawing to the main window ([Input and
  camera](systems/input_camera.md)).
- Reversed Z from the start. Owed at this step: an explanation of it ([Conventions and names](core/conventions.md)).
- **Debug lines from Rust,** proposed: lines in the world for one frame, a no-op in release builds ([Profiling and
  debugging tools](editor/debug_tools.md)). Why: they make step 8's physics visible. The rest of debug drawing comes in
  step 15.
- Debug labels on every pass, texture and buffer, so a GPU capture is readable.

Demos:
1. Step 4's hierarchy drawn as unlit cubes through a camera, some of them with a texture made in code.
2. Each cube's axes drawn as debug lines.

Done when Rust code draws textured meshes through a camera, on desktop and the web.

## 6. Loading a model

- `Task<T>` and the main-thread executor's public API (`run_async`) on the executor step 2 built for start-up, and
  reading bytes: a file on desktop, a fetch on the web ([Jobs and async](core/jobs.md)). `compute` and the time slice
  come in step 10; until then decoding runs on the main thread and may cause a hitch.
- **A glTF reader, used at runtime,** the first reader of the format library the import tools share later
  ([Assets and project files](world/assets.md#assets-created-at-runtime)). Why: the room can load a `.glb` directly,
  without a project format, an import cache or packs, and the reader is kept when those come. It reads meshes, the
  materials' colours and textures, and the nodes with their names and transforms, which step 8 spawns the level from.
- **An image reader** for the textures inside the `.glb` (PNG and JPEG), on `image` on every target, proposed. The
  browser's own decoder comes in step 11. Why: one path to start with, at the cost of a larger `.wasm`.
- `Asset<T>` for loaded data: counted, freed at frame end, and read through `get()` each time. Why `get()` now: data
  can then be swapped later (hot reload) without changing game code. A failed load is an error the game handles;
  placeholders come with the asset pipeline (step 11).
- `cargo xtask demo --web` serves a demo's asset files next to the page.
- **Open questions settled in this step** ([Open questions](open.md), marked step 6): an already-finished task.

Demos:
1. A textured `.glb` loads while the cubes are on screen, and appears next to them when it is ready.
2. Dropping its last reference frees it, shown in the log.

Done when a Rust game loads a textured model from a file and draws it, on desktop and the web.

## 7. Keyboard and mouse

- Raw keyboard and mouse input, read per frame: the engine's own key type by physical position, `pressed`,
  `justPressed` and `justReleased`, mouse buttons and mouse motion ([Input and camera](systems/input_camera.md)).
  Actions, rebinding and gamepads come in step 13.
- Cursor modes, and application focus with held keys released ([Windowing and display](systems/windowing.md)).
- **Open questions settled in this step** ([Open questions](open.md), marked step 7): the axis directions of mouse
  motion.

Demos:
1. A first-person camera flies around step 6's model with a locked cursor; holding a key and switching away from the
   game releases it.

Done when a first-person camera moves around a loaded model with keyboard and mouse, on desktop and the web.

## 8. Milestone: the first room

A minimal first-person game in one level: a few rooms or hallways, something to find, a door it opens, and an exit.
Made in Rust, loading its level from a `.glb`; no packs, scenes, scripts, look, audio or UI yet. Proposed. Why: the
engine is used by a game long before the first game, and the steps after it have a shared test case. It is a tech demo,
not the first game, so it doesn't count towards 1.0 ([Principles and
constraints](goals/principles.md#version-0-stays-flexible)).

- The physics it needs, pulled forward from step 16 behind the engine's own API: static colliders, a ray query, and
  the kinematic character controller, with the colliders drawn as debug lines ([Physics](systems/physics.md)).
- **Physics compares every collider with the world each frame,** proposed, to find new, moved and despawned ones (the
  door moves, the key disappears). Why: change tracking comes in step 15, and a room has few colliders.
- **The player moves per frame, not in the fixed update,** proposed. Why: fixed-step movement judders on displays
  faster than 60 Hz until interpolation exists (step 16), and raw input is read per frame. It moves to the fixed update
  with interpolation.
- Everything else is game code on steps 1 to 7: the level's objects are spawned by Rust code from the glTF's nodes,
  picking up is a ray query and a key press, a door opens by moving its transform, the exit is a distance check.
  Without in-game text, the ending resets the room or turns the screen black.
- **Open questions settled in this step** ([Open questions](open.md), marked step 8): a collider's local centre and
  rotation.

Demos:
1. Walking the level with collision: the character controller against static colliders, with the colliders and the
   pick-up ray drawn.
2. Looking at the key and picking it up opens the door.
3. Reaching the exit ends the game.

Done when the room plays from start to exit on desktop and the web.

## 9. Reflection and configuration

- Component UUIDs, on step 4's component registration. Reflection: serde values plus a derived schema; decide the
  derive crate here ([Reflection](world/reflection.md)).
- The typed configuration on top of it: sections registered in the entry point, the layered files, the command-line
  layer, and the engine's early sections; their steps go at the top of the start-up function
  ([Configuration](core/configuration.md)). Why after reflection: sections use its derive, for paths, field handles and
  locks.
- The main window's settings, vsync and the frame cap from the configuration ([Windowing and
  display](systems/windowing.md)).
- **The rest of frame pacing:** logic-only frames at the background rate while the main window can't present, then the
  hardcoded test cap removed; and an unfocused game capped at the same rate ([Time and the frame](core/frame.md)). Why
  here: the background rate is a setting.
- **The smoke run** over every demo ([Error handling](core/errors.md)).
- **Open questions settled in this step** ([Open questions](open.md), marked step 9): first the configuration chapter
  revisited against a write-up of its intended use (with `--config`), then reserved configuration section names, engine
  and game log levels, argument namespaces, arguments against settings, and how the engine finds the project's
  configuration files during development; verifying frame pacing on Windows and Linux
  once the command line sets vsync and the frame cap; frames during Windows' resize and move loops.

Demos:
1. A component round-trips through its reflected form, and the log prints its schema.
2. The first room's window title and size come from `config.toml`, the command line (on the web, the loader's
   arguments) overrides them, and its mouse sensitivity comes from the room's own configuration section.
3. Vsync and the frame cap, set from the command line, change the frame rate; with them, frame pacing is measured on
   each platform. The window demo keeps logging while minimized.

Done when the first room is configured from a file and the command line, on desktop and the web, and the smoke run
passes.

## 10. Debugging tools, jobs and parallel systems

- The development overlay with the puffin flamegraph and stats, the development console over settings, and pause, step
  and time scale from it ([Profiling and debugging tools](editor/debug_tools.md),
  [Configuration](core/configuration.md)). egui draws itself as the last pass on each window's surface, which becomes
  the render graph's final pass in step 15.
- **An entity list in the overlay,** proposed: the hierarchy, and the selected entity's components shown and edited
  through reflection. Why: a first version of the editor's inspector and of runtime inspection.
- Memory attribution by logical counters, shown in the overlay ([Lifecycle and memory](core/lifecycle.md)).
- The rest of the job system: frame work on rayon, `compute` on background workers of its own, budgeted work on the
  web ([Jobs and async](core/jobs.md)).
- **Systems run in parallel:** the scheduler runs each group's systems at once, with the schedule view ([Time and the
  frame](core/frame.md)). After the overlay, so the flamegraph and the schedule view show what it does.
- **Open questions settled in this step** ([Open questions](open.md), marked step 10): cursor shapes and the
  development overlay (panels, profiler recording, diagnostics, input and cursor while open, the egui integration, the
  flamegraph) with the overlay; services called from parallel systems with the scheduler.

Demos, in the order they are built:
1. **Overlay:** the first room with the flamegraph and the stats, in a browser too.
2. **Console:** it changes the room's settings live, pauses, steps, changes the time scale, and toggles the colliders
   view.
3. **Entity list:** editing the door's transform moves it. The memory counters show entity and component counts;
   despawning entities brings them down.
4. **Jobs:** long `compute` work runs without a hitch, visible in the flamegraph; on the web it is split into small
   jobs.
5. **Parallel systems:** step 4's hash is the same with one worker thread, with many, and in a browser, and the
   schedule view shows which systems ran in parallel.

Done when the overlay and console work in the first room on desktop and the web, and systems run in parallel with the
same result as on one thread.

## 11. Asset pipeline

- The project format: JSON files, one settings file per asset, and the regenerable import cache
  ([Assets and project files](world/assets.md)).
- One format library for the tools and the player, grown from step 6's reader: `weimport` and `weassetconv` on it.
  `weshc` joins them in step 15.
- `AssetRef<T>`, loading by ID through the manifest, decoding with `compute` (images on the web through the browser's
  decoder), and placeholders. The hot-reload API shape goes in now; reloading itself comes later. **Fixed:** "API
  first" ([Assets and project files](world/assets.md)).
- Packs and the manifest, loaded on desktop and the web, with texture formats chosen per target at build time and
  variants in the web build ([Building and shipping](editor/shipping.md)).
- **Open questions settled in this step** ([Open questions](open.md), marked step 11): sub-asset IDs, type UUIDs and
  format versions in packs and caches, multi-file formats and staleness, optional asset fields, editor-made bulk data,
  asset path rules, CLI conventions.

Demos:
1. The CLI tools turn the first room's `.glb` and a PNG into the import cache and then a pack; the pack tool lists its
   contents.
2. The room loads its level from the pack and plays the same; a demo setting delays a texture, so its placeholder shows
   first.

Done when the CLI tools turn a glTF and a PNG into a pack that the first room loads and draws in a browser.

## 12. Scenes

- The scene asset, instances with scene properties, one root per scene, `load`, `unload` and `switch`, the start
  scene, global entities, and finding by type and tag ([Scenes](world/scenes.md)).
- `Name`, whose first user is the tags ([Conventions and names](core/conventions.md#names)).
- **Writing entities to a scene file from Rust,** proposed: the serializer the editor will save with ([Assets and
  project files](world/assets.md#references-in-serialized-data)). Why: there is no editor yet to make scene files
  with.

Demos:
1. The first room's spawn code writes the level to a scene file once; the room then loads from that scene in a pack
   and plays the same.
2. The exit switches to a second room without a frame hitch: global entities survive, and entity and asset counts
   return to their level ([Lifecycle and memory](core/lifecycle.md)).
3. One door scene, instanced several times with different scene properties.

Done when a game made entirely in Rust switches between two scenes loaded from packs, without a frame hitch.

## 13. Input actions and gamepads

- Input actions in one input asset, the per-step input record, action sets and rebinding, and gamepads through gilrs,
  on step 7's keys and mouse ([Input and camera](systems/input_camera.md)).
- Fullscreen ([Windowing and display](systems/windowing.md)). IME and the clipboard come with text fields (step 17),
  file drop with the editor (step 19).
- **Open questions settled in this step** ([Open questions](open.md), marked step 13): analog press thresholds, several
  devices on one action, scroll directions, unmapped keys.

Demos:
1. The input asset's actions are logged as they fire, from keyboard, mouse and gamepad, including one rebound at
   runtime.
2. The first room played through actions, with keyboard and mouse or a gamepad.

Done when the first room plays with keyboard and mouse or a gamepad through the input asset, on desktop and the web.

## 14. Scripting

- boa with TypeScript compiled by `tsc`, script components with exported properties, the callbacks, async waits and
  the settle point ([Scripting](scripting/README.md), [Script API](scripting/api.md)).
- Signals ([Signals](scripting/signals.md)).
- `webuild types`, the build tool's first command, which writes the generated `.d.ts`
  ([Scripting](scripting/README.md)).
- Script errors that never crash the engine, the loop limit, and the generated `.d.ts` ([Error
  handling](core/errors.md), [Documentation](editor/documentation.md)).

Demos:
1. A spinning script with an exported speed, changed in the overlay.
2. A "key picked up" signal, and the door opening after an `await`.
3. A demo setting loads broken scripts: the error is logged with its `.ts` line while the game keeps running, and an
   endless loop becomes a script error.

Done when the first room's game logic (step 8) is TypeScript scripts, with the same behaviour on desktop and the web.

## 15. Renderer steps 0 to 2: the foundation, unlit complete, 2D basics, the first-game kit

- **Fixed (step 0):** the render graph with injection points; views; the retained GPU scene, fed by change tracking;
  shared mesh buffers; `weshc` with shading-model wrapping and pass variants; the `rgba16float` target with tonemapper
  None and sRGB output; compute passes and compute shaders from the start. Unlit on top, replacing step 5's built-in
  pass ([Renderer](rendering/README.md), [Renderer architecture](rendering/architecture.md), [Shaders and
  materials](rendering/shaders.md)). The device and the debug labels are in since steps 2 and 5.
- The rest of the camera: orthographic projection, several cameras with an order and a viewport, and a window or a
  render texture as the target ([Input and camera](systems/input_camera.md)).
- **The rest of debug drawing,** proposed: arrows, boxes and spheres, for one frame or a duration, depth-tested or on
  top, drawn by an engine pass at an injection point, plus the toggle for the bounds view ([Profiling and debugging
  tools](editor/debug_tools.md)). Why: the first engine pass at an injection point. Its script API comes along; text
  in the world comes with text (step 17).
- **Fixed (step 1):** alpha clip and blending with a sorted transparent pass, vertex colours, a sky, sprites with an
  explicit 2D sort order, pixel-art texture settings, and the compute API outside the frame.
- **Fixed (step 2):** fullscreen post materials at injection points, a low-resolution view upscaled with nearest
  filtering, distance fog, custom interpolators, and vertex-stage access to the clip-space position
  ([Renderer](rendering/README.md)).
- **Open questions settled in this step** ([Open questions](open.md), marked step 15): shader validation targets, the
  variant cache key, `weshc`'s source map, engine-owned bind groups, multi-valued keywords, missing vertex streams,
  the pipeline cache, labels in release, per-view state across frames, the viewport's origin, removal tracking.

Demos, in the order they are built:
1. The first room through the render graph: the `rgba16float` target and the sRGB output, its labelled passes visible
   in a GPU capture, looking the same as before.
2. `weshc` compiles the Unlit shading model and a shader on it; a broken shader reports its file and line.
3. On desktop, a second window shows the room through a second camera.
4. A compute pass writes a texture that an unlit material samples.
5. Debug drawing: arrows and a timed trail of spheres, and the bounds view toggled from the console.
6. Renderer step 1: a small 2D scene of pixel-art sprites in sort order; glass and a sky in the first room; a compute
   job outside the frame logs its read-back result.
7. Renderer step 2: the first room with the PSX look.

Done when the first room has the PSX look as a user shading model plus post materials, and a small 2D scene works
too.

## 16. Physics and audio

- The rest of physics on rapier, after step 8's static colliders, ray query and character controller: rigid bodies,
  the other queries, collision layers, physics materials and surface types, and the four callbacks
  ([Physics](systems/physics.md)). Change tracking (step 15) replaces step 8's comparison of every collider.
- **Interpolation of displayed poses,** as an addition to render preparation, and the player's movement in the fixed
  update ([Time and the frame](core/frame.md)). Why here: dynamic bodies move in 60 Hz steps, which judders on faster
  displays.
- The engine's own mixer (desktop output thread, web audio worklet), `Sound` assets, sources and one-shots with
  playbacks, the bus tree, the listener, and the web's audio unlock ([Audio](systems/audio.md)).
- **Open questions settled in this step** ([Open questions](open.md), marked step 16): pausing one audio source, and
  watching the 60 Hz fixed rate.

Demos:
1. A sound test: one-shots, a looping source, bus volumes from the console, and the web's audio unlock.
2. Positional sound in the first room: the door, a humming light.
3. Boxes to push, a trigger volume at the exit instead of the distance check, and footsteps by surface type.

Done when the first room uses trigger volumes and dynamic bodies, and has positional sound (the door, footsteps by
surface type), in a browser.

## 17. In-game UI and text

- UI screens of UI entities with CSS-shaped layout, UI units, input through the UI action set, full Unicode text with
  fonts and fallback, the localizable text type, and accessibility semantics ([In-game UI and
  text](systems/ui_text.md)).
- IME and the clipboard, for text fields ([Windowing and display](systems/windowing.md)).

Demos:
1. The first room's ending shows text instead of the black screen.
2. A main menu and a pause menu with mouse, keyboard and gamepad, and a text field with IME and paste.
3. Switching the language at runtime changes every text on screen.

Done when the first room has a main menu, a pause menu and in-game text that work with mouse, keyboard and gamepad.

## 18. Milestone: the first game

The small 3D project with a PSX look ([Why the engine exists](goals/why.md)), made in code and scripts with the CLI
tools, before the editor exists. Saves come in now if the game needs them ([Save games and
storage](world/save_storage.md)).

- **A basic `webuild`:** the release player, the packs and the resolved configuration for the desktop platform it runs
  on, and for the web a folder and a zip with the loader library and the default web template ([Building and
  shipping](editor/shipping.md)). Why here: the game ships before the editor exists. The project's own web templates,
  the macOS bundle and the editor's Build button come in step 19.
- **The crash message** for `fatal_error` and panics: a message box on desktop, the page message on the web ([Error
  handling](core/errors.md)). Why here: this is the first build that players run.
- **Open questions settled in this step** ([Open questions](open.md), marked step 18): Windows executable metadata and
  console, build identity, third-party licence notices, how a built game finds its configuration.

Demos:
1. A demo setting causes a panic or a `fatal_error`: the crash message box (on the web, the page message) and the log,
   with the right path taken for each.
2. `webuild` builds the first room for desktop and the web; both play outside the repository.

Done when the game is finished and playable on desktop and the web.

## 19. The editor

- The editor as a WutEngine game on egui: projects, the asset browser and import, the scene view, and the inspector
  built from reflection ([Editor](editor/README.md)).
- Every edit a change record through one edit API, undo and redo per document, atomic save, copy and paste.
- Play mode in its own process over the editor link, with live editing. **Fixed:** the play-mode window starts as a
  separate window; embedding it in the editor comes later.
- Building and shipping from the editor, through step 18's `webuild`: the Build button, the project's own web templates
  and the macOS bundle ([Building and shipping](editor/shipping.md)).
- Editor extensions in TypeScript and Rust; packages ([Packages](world/packages.md)).
- File drop, for dragging assets in ([Windowing and display](systems/windowing.md)).
- **The rest of the API for more windows:** the `ready()` task, close requests for other windows (closing one never
  quits), and on the web an error for a second window ([Windowing and display](systems/windowing.md)). Why here: the
  editor is the first program that needs several windows.
- **Open questions settled in this step** ([Open questions](open.md), marked step 19): the project marker and version
  check, one editor process per project, menu placement for extensions.

Demos:
1. The editor opens the first room's project, imports a dropped file, and shows a scene in the scene view with a
   read-only inspector.
2. Moving the door, undoing, redoing and saving: the saved file's diff shows only that field. Copy and paste between
   scenes.
3. Play runs the room in its own process: logs, errors and profiler frames reach the editor, a live edit moves the
   door in the running game, and a crash in the game leaves the editor running.
4. Desktop and web builds from the editor.
5. A TypeScript inspector attribute, a Rust extension window, and a package.
6. The window demo with more windows, awaited through `ready()`, each pulsing in its own colour: closing one leaves the
   others, closing the main window quits. On the web, the second window's error is logged.

Done when the first game's scenes can be opened, edited, played and built from the editor.

## 20. Jam-ready

- The install flow: a prebuilt editor download that detects what's missing and guides the toolchain install
  ([Why the engine exists](goals/why.md)).
- The template project with the drop-in first-person player, and a getting-started guide in the manual
  ([Documentation](editor/documentation.md)).
- **Fixed:** crash recovery through the change journal, required before the engine is called jam-ready
  ([Editor](editor/README.md)).
- Hot reload of assets and scripts in play mode ([Assets and project files](world/assets.md),
  [Scripting](scripting/README.md)).
- Frame-time snapping. **Fixed:** after the raw delta, before presentation timestamps ([Time and the
  frame](core/frame.md)).
- Save games and storage, if not done for the first game ([Save games and storage](world/save_storage.md)).

Demos: each item above checked on its own, then a mini jam, proposed: a second small game made with the editor in a
weekend, before the test with someone new.

Done when someone who has never seen the engine makes a small game with it in an afternoon, and it runs in a browser.

## 21. After jam-ready

- The rest of the renderer's feature order, in its **fixed** order (placing it after jam-ready is the proposal):
  simple lighting (3), shadows (4), many lights through clustered forward (5), PBR (6), post effects (7), GPU-driven
  rendering (8) ([Renderer](rendering/README.md)).
- The f64 build switch for `WorldPos`, when a game needs it ([Game size and precision](goals/game_size.md)).
- The render graph's tooling as the renderer grows: graph view, texture viewer, GPU time per pass, frame debugger
  ([Renderer architecture](rendering/architecture.md)).
- The shader graph and visual scripting on the shared node editor widget ([Shaders and
  materials](rendering/shaders.md), [Visual scripting](scripting/visual_scripting.md)).
- The "static" marking. **Fixed:** built together with its first user, such as baked lighting or navigation
  ([Conventions and names](core/conventions.md)).
- Features from [Later](later.md), by what the next game needs or by interest; replacing stand-ins by interest.
- **1.0** follows the first complete game shipped with the engine ([Principles and constraints](goals/principles.md)).

## Where a different order may suit you

- **The first game before or after the editor (step 18).** Before means sooner, and the engine's Rust-only path gets
  tested. After means the first game also tests the editor.
- **Scenes (step 12) after the first room** is proposed so the room's own Rust code writes the first scene files.
  Before it, the room would start as a scene, but its file would be written by hand.
- **A small render graph before the first room,** if building it is what you look forward to. The room doesn't need it.
- **Scripting before or after the renderer's steps 0 to 2.** It's proposed earlier because the script API shapes
  how everything after it is used.
- **UI (step 17)** is the decision the design is least sure about. Building only what the first game needs, then
  revisiting the design, may be better than building it all at once.
- **Shadows and simple lighting** might be wanted before the first game, if the PSX look turns out to need them.

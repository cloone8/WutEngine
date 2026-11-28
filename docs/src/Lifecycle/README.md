# Lifecycle

The lifecycle and state of the runtime can be controlled and changed in various ways, but consists
mostly of the [start-up phase](#start-up), and the [running phase](#running), with various escape hatches to [exit the runtime](#quitting).
You can also have your code respond to many of these lifecycle events through [hooks](./Hooks.md)

## Start-up

When the runtime is started, it enters the "start-up" phase. Here, the engine initializes its subsystems (including the renderer) and loads
the first level. Before this happens, it calls your custom entry-point, allowing you to configure the engine and register lifetime hooks before
they become relevant. 

After the first level is loaded, the engine calls the "started" hooks, and proceeds to the [running phase](#running).

## Running

This is the main runtime phase, and the one your app will spend the large majority of its time in. This phase continuously runs frames until
some event happens that exits the loop (see [quitting](#quitting) for a selection). How often these frames run and how large the gap is between
each frame depends on the "driver" and its settings. For example, the windowing system is the most common driver for interactive applications, and
runs frames as fast as possible unless throttled through vsync, or a frame limiter. The [headless driver](../Headless.md) runs frames at a 
fixed tickrate (if performance allows) instead.

## Quitting

At any point during the runtime phases, something can happen that tells the runtime to exit. This includes: 

- Fatal errors 
- A call to `runtime::quit()`
- An OS signal
- The user closing the main window through it's OS title bar.

Some of these are considered a "request", like the user exiting the application by closing the main window. In this case, applications can
reject the request (see [hooks](./Hooks.md)). Others are always permanent, and mean the application _will_ close soon (fatal erros and the `runtime::quit()` function, for example.)

When the runtime quits normally (not through a panic or fatal error), it fires the "quitting" hooks first, giving applications the chance to finalize anything that needs to be finalized. It then exits the process.

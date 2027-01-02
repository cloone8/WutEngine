# Time

Within WutEngine, there are multiple kinds of _time_, whose clocks are used for different purposes. Internally, WutEngine clocks are counted in 64-bit nanosecond counters. However, clocks are often also queryable in 32/64-bit floats, which are probably the ones most often used by WutEngine game developers. For the exact API, see the API documentation for the `time` module.

## Time scale

The time scale used by the engine. Can be used for slow-motion or fast-forward effects. Also influences the number of physics steps, so increasingly large time scales will result in increasing number of physics calculations per (real-life) second, which will affect game performance.

Setting this to `0` effectively pauses the game while still running frames (with a delta time of `0.0`), as opposed to pausing the game, which also skips certain game systems entirely.

## Pause

Although pausing uses a slightly different internal mechanic than setting the time scale to `0`, it has roughly the same effect, with the additional bonus of not running certain systems at all.

## Pausing vs. setting the time scale to zero

Both pausing and setting the time scale to zero stop the default _time_ clock. However, they are not the same thing:

|                            | Pause                                                        | Time scale `0`             |
| -------------------------- | ------------------------------------------------------------ | -------------------------- |
| Systems and scripts        | Skipped, except when marked _run while paused_               | Run with `delta == 0.0`    |
| Real-time timers and waits | Keep counting, but don't finish while their entity is paused | Count and finish as normal |

In short, they are meant for different things:

- Use **pause** for taking the player out of the game. Pause menu, loss of game focus, etc.
- Use **time scale zero** for gameplay moments: Photo mode, impact frames, time-stop, etc.

## Time

The main game time clock. The one most commonly used. Counts the time starting from the first frame after the runtime starts, scaled by the engine time scale and the pause state. Should be used for most game logic. When in doubt, use this.

## Real time

The same as `time`, but is not affected by `time_scale` or `pause`. This means it can be used for timing UI animations in a pause menu, for example, or for timers that should stick to the real-world time.

Notably, this clock _must_ be used by timers or code that takes the game out of pause or out of time-scale zero, as otherwise the time used by the timer/code never advances.

## Fixed time

Used in physics and other fixed-time steps. Increases in steady increments only, in order to facilitate deterministic logic.

### Interaction with the time scale and pause

Although the fixed time is not affected by the time scale in the sense that the fixed-time steps are shorter or longer, the time scale does affect how often the fixed steps are run, in a real second. For example, if the fixed timestep is set to 1/60th of a real-time second (60Hz) with time scale `1.0`, then setting the time scale to `0.5` still runs 60 fixed steps (each with a fixed delta of `1.0 / 60.0`) in one _scaled_ second. However, that scaled second now takes two real-time seconds, which effectively halves the number of fixed steps run per real second.

## Clamping

The runtime has a maximum length of time that one frame may take. This prevents large catch-up frames after a hitch, or when a window stalls for some reason. This is currently set to `0.25` seconds. This means that, if for any reason, the time between two frames is longer than `0.25` seconds, the time is instead clamped to that maximum value, and the game "misses" some time. This does not apply to _real time_, which is always unscaled. This means that the unscaled/real delta might be very large on occasion.

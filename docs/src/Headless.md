# Headless

WutEngine supports running fully headless on native platforms. This removes the renderer and the windowing
system, so that the application can be used as a dedicated server, or anything else you can imagine that doesn't need a
visible window. 

For now, you can achieve this by turning off the `interactive` default feature by using:

```toml
[dependencies]
wutengine = { version = "*", default-features = false }
```

to disable the default features, and then re-enabling the actually desired features manually.

In the future, it will also be possible to instead enable headless mode at startup using a command-line argument.

> [!NOTE]
> Web always needs a canvas, and cannot run headless.

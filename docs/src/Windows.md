# Windows

When not running in [headless mode](./Headless.md), the runtime automatically creates the main window for you. You can interact with the main
window using the window API (`wutengine::window::Window`), and you can obtain a handle to the main window using `Window::main`. 

If you want to open a new physical window, you can use `Window::create` (see the API documentation for arguments).

> [!WARNING]
> Opening new physical windows is currently only supported on desktop.

When multiple windows are open, the main window is used for frame-pacing. Any other windows are rendered whenever the main window is rendered,
which might cause them to appear jittery. The engine runtime tries its best to keep the windows consistent and smooth, but if the windows are
placed on different monitors with different refresh rates, this might be impossible.

## Clear Color

When a window is being rendered, it is first cleared to an even color. This clear color can be set using the `Window::set_clear_color` function.
Setting this color can be done from any thread, at any point during the frame, but is only applied once during the start of the next frame. Setting
the color multiple times per frame applies only the last one. Reading the color returns the *current* clear color, not the one that will be applied the next frame.

> [!NOTE]
> Each camera also has its own clear color, meaning that the window clear color might not be visible if it's completely covered by one or more cameras.

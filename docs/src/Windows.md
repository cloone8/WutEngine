# Windows

When not running in [headless mode](./Headless.md), the runtime automatically creates the main window for you. You can interact with the main
window using the window API (`wutengine::window::Window`), and you can obtain a handle to the main window using `Window::main`. 

If you want to open a new physical window, you can use `Window::create` (see the API documentation for arguments).

> [!WARNING]
> Opening new physical windows is currently only supported on desktop.

When multiple windows are open, the main window is used for frame-pacing. Any other windows are rendered whenever the main window is rendered,
which might cause them to appear jittery. The engine runtime tries its best to keep the windows consistent and smooth, but if the windows are
placed on different monitors with different refresh rates, this might be impossible.

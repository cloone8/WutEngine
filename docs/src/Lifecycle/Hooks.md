# Hooks

The WutEngine runtime has various hooks that an application can register a handler for. Multiple handlers are allowed,
and handlers are run in registration order. Applications can register handlers at any time, and from any thread (although some handlers stop being relevant once they've been fired once.)

To see the actual signatures and how to register a handler, see the API documentation
for `wutengine::runtime::hooks`.

## `started`

Fired by the runtime when the runtime is finished with startup, and right before it starts to run actual frames. This allows
applications to modify the runtime and the world before any frame logic is run.

## `quit_requested`

Fired by the runtime if a cancelable quit request was sent to the runtime. This can happen when the user tries to close the main window
through the OS title bar, or through a (non-fatal) termination signal, for example. Handlers get a quit request object that allows them
to reject the quit request, and keep the runtime running. If one handler cancels the request, this cannot be overridden by other handlers.

> [!CAUTION]
> This event is not always sent. For example, calls to `runtime::quit()`, fatal termination signals from the OS, fatal errors, etc. all 
> quit the runtime without allowing applications to cancel them.

## `quitting`

Fired by the runtime for any quit that's not due to a `runtime::fatal_error` or `panic!`. Allows for cleanup and finalization. Applications
are advised to keep their handler runtime short, as a hanging application in a `quit` hook might receive a fatal termination signal (by the OS, the user, etc.) that can forcefully exit the process and ignore and handlers.


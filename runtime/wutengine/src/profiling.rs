//! Profiling

pub use ::profiling::*;

/// Enables the profiling scopes and servers, if profiling is enabled for this build
pub fn enable_profiling() {
    #[cfg(all(feature = "profiling", not(target_arch = "wasm32")))]
    imp::enable_profiling();
}

/// Disables the profiling scopes and servers, if profiling is enabled for this build
pub fn disable_profiling() {
    #[cfg(all(feature = "profiling", not(target_arch = "wasm32")))]
    imp::disable_profiling();
}

#[cfg(all(feature = "profiling", not(target_arch = "wasm32")))]
mod imp {
    use profiling::puffin;
    use puffin_http::Server;
    use wutengine_sync::Mutex;

    use crate::log;

    static SERVER: Mutex<Option<Server>> = Mutex::new(None);
    pub(super) fn enable_profiling() {
        puffin::set_scopes_on(true);
        set_server_state();
    }

    pub(super) fn disable_profiling() {
        puffin::set_scopes_on(false);
        set_server_state();
    }

    fn set_server_state() {
        let should_be_on = puffin::are_scopes_on();
        let mut server = SERVER.lock();

        match (should_be_on, server.as_mut()) {
            (true, None) => {
                // Create a server
                let new_server =
                    match Server::new(format!("0.0.0.0:{}", puffin_http::DEFAULT_PORT).as_str()) {
                        Ok(s) => s,
                        Err(e) => {
                            log::error!("Failed to start profiling HTTP server: {e}");
                            return;
                        }
                    };

                *server = Some(new_server);
            }
            (false, Some(_)) => {
                // Shut down server
                *server = None;
            }
            _ => {
                // Already in proper state
            }
        }
    }
}

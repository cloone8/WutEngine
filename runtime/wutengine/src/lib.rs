#![doc = include_str!("../README.md")]

#[doc(inline)]
pub use wutengine_log as log;
pub mod graphics;
mod panic_handling;
mod platform;
pub mod profiling;
pub mod runtime;
pub mod time;
pub mod window;
pub use wutengine_macro::main;
pub mod args;
#[doc(inline)]
pub use wutengine_ecs as ecs;
#[doc(inline)]
pub use wutengine_math as math;

cfg_select! {
    target_arch = "wasm32" => {
        /// Alias to the proper `Instant` type depending on the target platform
        pub(crate) type SysInstant = web_time::Instant;
    }
    _ => {
        /// Alias to the proper `Instant` type depending on the target platform
        pub(crate) type SysInstant = std::time::Instant;
    }
}

mod build_config_checks {
    //! Build config checks. Should not contain logic

    #[cfg(all(target_arch = "wasm32", not(feature = "interactive")))]
    compile_error!("Web builds cannot be headless");
}

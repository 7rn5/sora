pub mod models;
pub mod scramble;
pub mod stats;
pub mod timer;

#[cfg(target_arch = "wasm32")]
pub mod app;

#[cfg(target_arch = "wasm32")]
pub mod storage;

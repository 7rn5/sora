pub mod compact_scramble;
pub mod models;
pub mod preferences;
pub mod scramble;
pub mod stats;
pub mod timer;
pub mod training;

#[cfg(target_arch = "wasm32")]
pub mod api;
pub mod export;

#[cfg(target_arch = "wasm32")]
pub mod app;

#[cfg(target_arch = "wasm32")]
pub mod scramble_worker;

#[cfg(target_arch = "wasm32")]
pub mod storage;

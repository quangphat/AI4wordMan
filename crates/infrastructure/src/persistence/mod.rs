//! JSON file persistence (no database in v1, L2 §3.12).

mod app_paths;
mod json_file_store;

pub use app_paths::AppPaths;
pub use json_file_store::JsonFileStore;

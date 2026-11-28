//! Base traits shared by domain models ("base classes" in project convention).
//!
//! - [`Entity`]: identity + creation time, with generic lookup helpers.
//! - [`StateMachine`]: guarded state transitions with a default `transition_to`.
//! - [`VersionedDocument`]: JSON documents persisted with a `schemaVersion`.

mod entity;
mod state_machine;
mod versioned_document;

pub use entity::{Entity, find_by_id, find_by_id_mut, remove_by_id};
pub use state_machine::StateMachine;
pub use versioned_document::VersionedDocument;

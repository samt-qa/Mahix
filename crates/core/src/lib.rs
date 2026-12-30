//! Platform-independent decisions: what belongs to an app, what is safe to touch, how to undo.
pub mod command;
pub mod model;
pub mod normalize;
pub mod protect;
pub mod quarantine;
pub mod score;
pub mod snapshot;

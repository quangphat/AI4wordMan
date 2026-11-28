//! AI4WardMan application layer.
//!
//! Use-case services (command routing, settings, access policy) and the
//! ports (traits) that infrastructure adapters implement. No OS, network or
//! UI code lives here (L2 §1 "Ports and adapters").

pub mod constants;
pub mod ports;
pub mod services;

#[cfg(test)]
mod test_support;

/// Re-exported so adapters implement the async ports with the same macro.
pub use async_trait::async_trait;

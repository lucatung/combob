//! ComboSight desktop application logic, independent of the window and GPU lifecycle.
//!
//! [`agent`] is the ComboSight integration that exposes the application to an agent, and the workflow
//! it edits is the [`combosight_workflow`] crate. The `combosight` binary adds the window, renderer, and
//! egui panels on top, so these application contracts can be tested headlessly.

pub mod agent;
pub mod config;

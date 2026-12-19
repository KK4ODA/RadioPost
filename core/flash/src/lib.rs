// SPDX-License-Identifier: MIT OR Apache-2.0
//! RadioPost Flash: copies an operator's ham programs to a USB stick, already set up, and starts
//! them from the stick on another Windows laptop without admin rights, leaving nothing behind.
//!
//! The parts: [`scan`] finds the programs on the home computer by their [`recipe`]s; [`stick`]
//! copies them and keeps the stick's state; [`vb6`] makes the manifests that let VARA run its
//! controls unregistered; [`interface`] finds the radio interface plugged in; [`launch`] writes
//! the stick's drive letter and that interface into each program's settings and starts it;
//! [`swap`] puts settings no option moves in the laptop's folders and takes them back;
//! [`panel`] is the window's page and its API. Everything Windows answers goes through
//! [`system::System`].

pub mod interface;
pub mod launch;
pub mod panel;
pub mod recipe;
pub mod rewrite;
pub mod scan;
pub mod stick;
pub mod swap;
pub mod system;
pub mod vb6;
#[cfg(windows)]
pub mod windows;

#[cfg(test)]
mod testing;

// SPDX-License-Identifier: MIT OR Apache-2.0
//! A Winlink client inside RadioPost's programs.
//!
//! RadioPost's own protocols never speak B2F (design D58). An operator who also has a Winlink
//! account may keep it in the same program, with its own mailbox: this crate is that client's
//! protocol. [`lzhuf`] is the compression every B2F message travels in.

pub mod b2f;
pub mod exchange;
pub mod lzhuf;
pub mod mailbox;
pub mod message;
pub mod packet;

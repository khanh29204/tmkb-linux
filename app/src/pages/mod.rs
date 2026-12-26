//! One view per navigation rail entry.

pub mod firmware;
pub mod key_colors;
pub mod keys;
pub mod lighting;
pub mod macros;
pub mod music;
pub mod settings;

use std::rc::Rc;

use crate::backend::{Session, Status};

/// What every page gets: the keyboard and what was found at connect.
#[derive(Clone)]
pub struct PageContext {
    pub session: Rc<Session>,
    pub status: Status,
}

/// Requests a page sends up to the window.
pub enum PageEvent {
    /// Open the keyboard again (after a firmware run or a profile import).
    Reconnect,
}

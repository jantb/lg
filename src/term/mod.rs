//! Running another terminal program inside lg.

pub(crate) mod graphics;
mod keys;
mod links;
mod mouse;
mod pty;
mod screen;

pub(crate) use graphics::{Graphics, Uploads};
pub use keys::{encode_key, encode_paste};
pub(crate) use mouse::encode_click;
pub use mouse::encode_wheel;
pub use pty::{PtyMsg, PtyProcess, Spawn};
pub use screen::render_screen;
pub(crate) use screen::render_with_graphics;

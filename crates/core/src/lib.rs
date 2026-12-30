//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod arke;
pub mod banner;
pub mod blink;
pub mod bluetooth;
pub mod bubble;
pub mod calc;
pub mod calendars;
pub mod codes;
pub mod config;
pub mod copilot;
pub mod counters;
pub mod covers;
pub mod date;
pub mod downloads;
pub mod edit;
pub mod feeds;
pub mod finding;
pub mod finger;
pub mod flow;
pub mod folders;
pub mod gpu;
pub mod groups;
pub mod habits;
pub mod hush;
pub mod i18n;
pub mod ics;
pub mod jumps;
pub mod keyboard;
pub mod layout;
pub mod looks;
pub mod lyrics;
pub mod night;
pub mod phone;
pub mod qr;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod secrets;
pub mod start;
pub mod stash;
pub mod stats;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray;
pub mod tray_kept;
pub mod tray_menu;
pub mod usage;
pub mod wheel;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The name of the program, as people see it.
pub const APP: &str = "Smooth Glass";
/// The one its folder with the settings has, and its entry among what starts with Windows. It stays, or both would be lost.
pub const KEPT: &str = "Smooth";

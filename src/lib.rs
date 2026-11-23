//! Shared BBC Micro hardware, audio, video, controller, and macOS platform modules
//! used by both `bbc_repton` (**Repton +**: Repton 1 & Repton 3) and `bbc_repton2` (**Repton 2**).

pub mod assets;
pub mod audio;
#[cfg(target_os = "macos")]
pub mod gc_pad;
pub mod key_strip;
#[cfg(target_os = "macos")]
pub mod mac_font;
#[cfg(target_os = "macos")]
pub mod mac_icon;
#[cfg(target_os = "macos")]
pub mod mac_objc;
#[cfg(target_os = "macos")]
pub mod mac_window;
pub mod pad;
pub mod soundscape;
pub mod video;

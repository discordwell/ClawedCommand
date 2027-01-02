//! Units that walk. Every figure is one drawn picture, taken apart at its
//! joints: a [`rig::Rig`] says where head, legs and tail are, the `puppets`
//! tool cuts and bends the picture by it into a [`puppet::Puppet`], and
//! [`motion`] moves the joints, for as many pictures a second as the screen has.
//!
//! Nothing here knows the game or its engine, so the tool builds in seconds:
//! `cargo run -p cc_puppet --features tool -- strip nuisance hisser`.

#[cfg(feature = "tool")]
pub mod bake;
pub mod motion;
#[cfg(feature = "tool")]
pub mod paint;
pub mod puppet;
pub mod rig;

//! The PSG Desktop Design System: one egui implementation of the PSG look for both desktop apps.
//!
//! [`psg_brand`] holds the tokens as plain data (colours, radii, spacing, sizes, tones), so the
//! installers, the website and the tests can read them too. This crate turns those tokens into
//! egui: the one style of both light and dark themes ([`style::apply`], [`style::install`]), the
//! shared interface fonts ([`fonts`]), how controls answer the pointer ([`press`]), and the
//! components the workspaces are built from ([`widgets`], [`layout`], [`notice`]). Panopage
//! (`crates/ui-egui`) installs its style and draws its pill and ghost buttons from here; the
//! style keeps a product's accent, so another PSG app built on it looks and behaves the same with
//! only the accent to tell it apart. The written guide is `docs/design-system.md`.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod fonts;
pub mod icons;
pub mod keys;
pub mod layout;
pub mod notice;
pub mod palette;
pub mod press;
pub mod style;
pub mod widgets;

pub use palette::Palette;
pub use psg_brand::{Product, Tone};
pub use psg_i18n::ui_text;

#[cfg(test)]
mod tests;

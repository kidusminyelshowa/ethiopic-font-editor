//! AI assistance through the Claude API: a whole-font consistency review
//! and spacing and kerning proposals. Every answer is a proposal the
//! designer accepts or rejects; nothing changes the project here.

pub mod client;
pub mod measure;
pub mod openrouter;
pub mod tasks;

pub use client::{AiError, Ask, Claude, Usage};
pub use measure::{glyph_table, GlyphRow};
pub use openrouter::OpenRouter;
pub use tasks::{KernProposal, Proposals, Review, ReviewItem, SpacingProposal};

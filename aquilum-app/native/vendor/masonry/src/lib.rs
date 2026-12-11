// Copyright 2018 the Xilem Authors and the Druid Authors
// SPDX-License-Identifier: Apache-2.0

#![cfg_attr(not(test), warn(unused_crate_dependencies))]
#![expect(clippy::cast_possible_truncation, reason = "Deferred: Noisy")]

pub mod properties;
pub mod widgets;

pub use accesskit;
pub use masonry_core::imaging;
pub use masonry_core::palette;
pub use masonry_core::{app, core, dpi, kurbo, layout, parley, peniko, ui_events, util};
pub use parley::{Alignment as TextAlign, AlignmentOptions as TextAlignOptions};

//! The app.
// A build for another system has it for its tests alone.
#![cfg_attr(not(any(target_os = "ios", test)), allow(dead_code))]

use std::sync::Arc;

use masonry::layout::Length;
use masonry::peniko::{Blob, Color};
use masonry::properties::Padding;
use masonry::theme::{TEXT_COLOR, TEXT_SIZE_NORMAL};
use oxi_view::{Device, Fonts, Look, Wheel};
use oxios_xilem::Build;
use xilem_masonry::WidgetView;
use xilem_masonry::style::Style;
use xilem_masonry::view::{MainAxisAlignment, button, flex_col, label, sized_box};

/// The app: all it knows.
pub struct Counter {
    pub count: u32,
    device: Device,
}

/// Black by night, as `oxi-view` has it where a view says nothing, and paper by day.
pub struct DayAndNight;

pub struct Theme {
    light: bool,
    ground: Color,
    words: Color,
}

impl Look for DayAndNight {
    type Theme = Theme;
    type Scroll = Wheel;

    fn theme(device: &Device) -> Theme {
        let (ground, words) = match device.dark {
            true => (Color::BLACK, TEXT_COLOR),
            false => (
                Color::from_rgb8(0xfa, 0xf8, 0xf2),
                Color::from_rgb8(0x20, 0x20, 0x20),
            ),
        };
        Theme {
            light: !device.dark,
            ground,
            words,
        }
    }

    fn light(theme: &Theme) -> bool {
        theme.light
    }
}

impl oxi_view::App for Counter {
    type Look = DayAndNight;

    fn view(&mut self) -> impl WidgetView<Counter> + use<> {
        let Theme { ground, words, .. } = self.theme(&self.device);
        let size = |drawn| self.device.letters.size(drawn);
        let insets = self.device.insets;
        let content = flex_col((
            label(self.count.to_string())
                .text_size(size(48.0))
                .color(words),
            button(
                label("One more")
                    .text_size(size(TEXT_SIZE_NORMAL))
                    .color(TEXT_COLOR),
                Counter::raise,
            ),
        ))
        .main_axis_alignment(MainAxisAlignment::Center);
        // The colour goes to the window's edges, and the rest stays clear of what the phone covers.
        sized_box(content)
            .padding(Padding {
                left: Length::px(insets.left),
                top: Length::px(insets.top),
                right: Length::px(insets.right),
                bottom: Length::px(insets.bottom),
            })
            .background_color(ground)
    }

    fn device(&mut self, device: &Device) {
        self.device = *device;
    }
}

impl Counter {
    fn raise(&mut self) {
        self.count += 1;
        let falls = cfg!(test) || std::env::args().any(|arg| arg == "fall");
        assert!(self.count < 3 || !falls, "it was asked to fall at three");
    }
}

impl oxios_xilem::App for Counter {
    const BUILD: Build = Build {
        name: "Counter",
        version: env!("CARGO_PKG_VERSION"),
        commit: "an example",
    };

    fn fonts() -> Fonts {
        let roboto = include_bytes!("../fonts/Roboto-Regular.ttf");
        Fonts::Only(Blob::new(Arc::new(roboto)))
    }

    fn begin(kept: &[u8], device: &Device) -> Counter {
        Counter {
            count: kept.try_into().map_or(0, u32::from_le_bytes),
            device: *device,
        }
    }

    /// So that the count is there again when the phone has ended the app out of sight.
    fn kept(&self) -> Vec<u8> {
        self.count.to_le_bytes().to_vec()
    }
}

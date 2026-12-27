//! A count, and a button that raises it: the smallest app with a Xilem view for its screen.

use oxios_xilem::{App, Device, Plain};
use xilem_masonry::WidgetView;
use xilem_masonry::view::{MainAxisAlignment, flex_col, label, text_button};

/// The app: all it knows.
struct Counter {
    count: u32,
}

impl App for Counter {
    type Look = Plain;

    fn begin(kept: &[u8], _: &Device) -> Counter {
        Counter {
            count: kept.try_into().map_or(0, u32::from_le_bytes),
        }
    }

    fn view(&mut self) -> impl WidgetView<Counter> + use<> {
        flex_col((
            label(self.count.to_string()).text_size(48.0),
            text_button("One more", |app: &mut Counter| app.count += 1),
        ))
        .main_axis_alignment(MainAxisAlignment::Center)
    }

    /// So that the count is there again when iOS has ended the app out of sight.
    fn kept(&self) -> Vec<u8> {
        self.count.to_le_bytes().to_vec()
    }
}

oxios_xilem::app!(Counter);

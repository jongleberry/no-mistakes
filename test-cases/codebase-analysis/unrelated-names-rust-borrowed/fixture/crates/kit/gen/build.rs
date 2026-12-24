mod widget {
    pub use app::widget::*;
}

use crate::widget::Widget;

fn main() {
    Widget.render_badge();
}

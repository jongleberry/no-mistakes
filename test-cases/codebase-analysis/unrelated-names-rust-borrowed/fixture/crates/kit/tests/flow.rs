mod support;

mod widget {
    pub use app::widget::*;
}

use crate::widget::Widget;

#[test]
fn flow() {
    Widget.render_badge();
}

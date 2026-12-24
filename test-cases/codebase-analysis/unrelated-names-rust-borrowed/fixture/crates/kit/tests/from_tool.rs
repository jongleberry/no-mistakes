mod widget {
    pub use app::widget::*;
}

use crate::widget::Widget;

#[test]
fn from_tool() {
    Widget.render_badge();
}

mod widget {
    pub use app::widget::*;
}

use crate::widget::Widget;

#[test]
fn from_loner() {
    Widget.render_badge();
}

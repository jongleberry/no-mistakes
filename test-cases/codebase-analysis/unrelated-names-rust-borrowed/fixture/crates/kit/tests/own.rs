mod widget {
    pub use app::widget::*;
}

use crate::widget::Widget;

#[test]
fn own() {
    Widget.render_badge();
}

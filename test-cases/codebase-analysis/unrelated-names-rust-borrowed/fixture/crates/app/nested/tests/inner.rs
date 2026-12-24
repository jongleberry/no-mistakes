mod widget {
    pub use app::widget::*;
}

use crate::widget::Widget;

#[test]
fn inner() {
    Widget.render_badge();
}

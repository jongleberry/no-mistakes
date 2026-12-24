mod borrowed_widget {
    use crate::widget::Widget;

    pub fn spaced(widget: Widget) {
        widget.render_badge();
    }
}

mod borrowed_widget {
    use crate::widget::Widget;

    pub fn part(widget: Widget) {
        widget.render_badge();
    }
}

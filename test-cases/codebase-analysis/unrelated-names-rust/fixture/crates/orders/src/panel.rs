use crate::gauge::Gauge;
use crate::ledger::Ledger;
use crate::socket::Socket;
use crate::tariff::Tariff;
use crate::widget::Widget;

pub fn panel(widget: Widget, gauge: Gauge, tariff: Tariff, ledger: Ledger, socket: Socket) {
    widget.render_badge();
    gauge.read_level();
    tariff.apply_tariff();
    ledger.post_entry();
    socket.open_port();
}

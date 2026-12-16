macro_rules! refund_order {
    ($ticket:expr, $floor:expr) => {{
        let id = $ticket.id;
        let amount = $ticket.amount;
        if id == 0 || amount < $floor {
            return $crate::helper::reject(id, amount);
        }
        $crate::helper::accept(id, amount)
    }};
}

macro_rules! cancel_order {
    ($order:expr, $limit:expr) => {{
        let id = $order.id;
        let amount = $order.amount;
        if id == 0 || amount < $limit {
            return named::helper::reject(id, amount);
        }
        named::helper::accept(id, amount)
    }};
}

macro_rules! send_order {
    ($order:expr, $limit:expr) => {{
        let id = $order.id;
        let amount = $order.amount;
        if id == 0 || amount < $limit {
            return $crate::helper::reject(id, amount);
        }
        $crate::helper::accept(id, amount)
    }};
}

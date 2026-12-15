pub fn inspect_summary(order: &Order) -> bool {
    let items = [order.id, order.amount];
    let summary = Summary {
        id: items[0],
        amount: items[1],
    };
    let Summary { id, amount } = summary;
    if id == 0 || amount < 0 {
        return false;
    }
    true
}

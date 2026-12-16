pub fn cancel_order<'a>(order: &'a Order) -> Result<Summary, &'static str> {
    let note = "/* no-mistakes-disable-file duplication */";
    let id = order.id;
    let amount = order.amount;
    if id == 0 || amount < 0 {
        return Err(note);
    }
    Ok(Summary { id, amount })
}

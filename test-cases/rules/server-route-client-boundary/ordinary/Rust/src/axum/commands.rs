// A queue command has a request-like call but no reqwest client in this file.
fn dispatch(id: u64) {
    queue().get(id).send();
}

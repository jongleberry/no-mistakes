pub fn record(ready: bool, events: &mut Vec<u8>) -> bool {
    if ready {
        return false;
    }
    events.push(1);
    true
}

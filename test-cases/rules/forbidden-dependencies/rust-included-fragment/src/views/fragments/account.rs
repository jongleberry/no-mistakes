// The including module imports `Session`, so this file reaches the server.
pub fn account(session: &Session) -> usize {
    session.secret.len()
}

import Post

extension Mailer {
    public func deliver(retries: Int = 1, done: () -> Void) { done() }
    public func deliver(id: Int) {}
}

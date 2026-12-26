import Post

extension Mailer {
    public func deliver(retries: Int = 1, done: () -> Void) { done() }
    public func deliver(id: Int) {}
}

extension Mailer {
    var queue: Queue { Queue() }
    func forward() { self.queue.send(to: "b") }
}

extension Mailer {
    public func forward(attempt: Int = 1, completion: () -> Void) {
        self.send(to: "relay")
    }
}

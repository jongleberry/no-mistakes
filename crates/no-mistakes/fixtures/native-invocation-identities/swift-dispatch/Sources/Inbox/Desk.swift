import Mirror

extension Desk {
    func flush() {
        self.mailer.send(to: "c")
        mailer.send(id: 3)
    }
}
typealias Finished = () -> Void

protocol Sender {
    func send(to address: String)
}

class Courier {
    func send(to address: String) {}
}

func dispatch(sender: Sender, courier: Courier, send: () -> Void) {
    sender.send(to: "protocol")
    courier.send(to: "class")
    send()
}

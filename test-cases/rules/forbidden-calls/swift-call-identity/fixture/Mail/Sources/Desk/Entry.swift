import Delivery

struct Queue {
    func send(to name: String) {}
}

func run(mailer: Mailer, queue: Queue) {
    mailer.send(to: "desk")
    mailer.send(id: 1)
    queue.send(to: "pending")
    mailer.forward {}
}

func clean(mailer: Mailer, queue: Queue) {
    mailer.send(id: 2)
    queue.send(to: "other")
}

func create() -> Mailer {
    return Mailer()
}

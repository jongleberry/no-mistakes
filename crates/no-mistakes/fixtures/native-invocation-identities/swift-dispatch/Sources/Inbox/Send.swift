import Post
import Extras

struct Desk {
    let mailer: Mailer
}

func run(mailer: Mailer, queue: Queue) {
    mailer.send(to: "a")
    mailer.send(id: 1)
    queue.send(to: "a")
    mailer.deliver {}
    let local = Mailer(id: 2)
    local.send(to: "b")
    Mailer.ready()
    emit()
    emit(1, 2)
    finish {}
    Factory.make()
    Parent.make()
    complete {}
    _ = Item(id: 1)
    _ = Item(text: "one")
    notify {}
    Worker.send()
    let worker = Worker()
    worker.send()
    record()
    worker.forward()
    worker.relay()
    LocalWorker().forward()
}

protocol Sending { func send(to address: String) }
extension Sending { func send(to address: String) {} }
class Base { func send(to address: String) {} }
class Child: Base { override func send(to address: String) {} }

func dynamic(sender: Sending, base: Base, callback: () -> Void) {
    sender.send(to: "a")
    base.send(to: "a")
    callback()
}

#if canImport(Other)
import Other
import func Other.hidden
func unavailable() { Other.hidden(); hidden() }
#endif

struct Audit {
    static func record(_ value: Int) {}
    static func record(_ value: String) {}
}

final class Outbox {
    func send(to address: String) {}
    func check() { self.send(to: "a") }
}

func overloads() {
    let outgoing = Post.Mailer(to: "a")
    outgoing.deliver(retries: 2) {}
    outgoing.deliver(id: 7)
    Audit.record(4)
}

func emit(_ values: Int...) {}
func finish(done: (() -> Void)? = nil) {}
final class Factory { class func make() {} }
class Parent { class func make() {} }

func complete(first: (() -> Void)? = nil, last: () -> Void) {}
struct Item { var id: Int }
extension Item {
    init(text: String) { self.id = 0 }
}

typealias Completion = () -> Void
func notify(done: Completion) {}
struct Worker {
    static func send() { safe() }
    func send() { risky() }
}
func safe() {}
func risky() {}

func record(_ value: String) { risky() }
func record(_ value: Int = 0) { safe() }

extension Staff {
    func forward() { self.perform() }
    func perform() { safe() }
}
typealias Staff = Worker

class LocalWorker {
    private func process() { safe() }
    private dynamic func dispatch() {}
    func execute() { self.process(); self.dispatch() }
}

extension LocalWorker {
    func submit() { safe() }
    func forward() { self.submit() }
}

extension Inbox.Worker {
    func relay() { self.perform() }
}

extension String {
    func projectHelper() {}
}

extension Sending {
    func preview() {}
    func forward() {
        self.preview()
        self.send(to: "test")
    }
}

func checkExtensions(value: String, sender: Sending) {
    value.projectHelper()
    sender.preview()
}

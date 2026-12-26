import Post

extension Worker {
    static func schedule() { self.send() }
    func start() { self.send() }
}

func receive(done: Finished) {}
func export(done: Post.Callback) {}
func review(text: String) {
    text.projectHelper()
    receive {}
    export {}
}

func localHelper() {}
func sharedSource() {
    Mailer.ready()
    localHelper()
    secondHelper()
}

struct Dispatcher {
    typealias Finished = Int
    func execute(done: Finished) {}
    func execute(block: () -> Void) {}
    func test() { self.execute {} }
}

struct Outer { struct Value {} }
func choose(value: Outer.Value) {}
func choose(done: () -> Void) {}
func nestedChoice() { choose {} }
struct Box<T> {}
func choose(value: Box<Int>) {}

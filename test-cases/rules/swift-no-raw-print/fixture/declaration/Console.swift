protocol Console {
    func print(_ value: String)
}

struct BufferedConsole: Console {
    func print(_ value: String) {
        Swift.print(value)
    }

    static func /* overload */
        print(_ value: Int) {}

    func flush() {
        print("flushed")
    }
}

func run(myfunc: () -> Void) {
    let callback = myfunc
    print("done", callback)
}

func describe() {
    let kind = TokenKind.func
    print(kind)
}

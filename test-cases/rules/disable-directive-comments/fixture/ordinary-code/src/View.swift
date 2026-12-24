func show() { if #available(iOS 15, *) { render() } } // no-mistakes-disable-line complexity: one check

func render() {}

let pattern = #"C:\"#

func pick(_ open: Bool) -> Int { // no-mistakes-disable-line complexity: two states
    return open ? 1 : 2
}

func one() -> Int { // no-mistakes-disable-line complexity: no longer needed
    return 1
}

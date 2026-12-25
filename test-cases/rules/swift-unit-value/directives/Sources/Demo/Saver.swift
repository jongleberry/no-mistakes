let root = #"C:\"#

func pick(_ open: Bool) -> Int { // no-mistakes-disable-line complexity: two states
    return open ? 1 : 2
}

func save(_ done: (Void) -> Void) { // no-mistakes-disable-line complexity: no longer needed
    done(())
}

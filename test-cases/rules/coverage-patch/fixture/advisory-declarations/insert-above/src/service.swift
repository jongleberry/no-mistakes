struct Service {
    func prelude() -> Int {
        return 1
    }

    func first(_ flag: Bool) -> String? {
        if flag {
            return nil
        }
        return "first"
    }

    func second(_ flag: Bool) -> String? {
        if flag {
            return nil
        }
        return "second"
    }
}

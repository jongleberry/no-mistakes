extension Lantern {
    func withShadowedLocal() -> Int {
        let shadowedLocal = 9
        return shadowedLocal
    }

    func withShadowedParam(shadowedParam: Int) -> Int {
        shadowedParam
    }

    func wrongOwnerOuterOnly() -> Int {
        outerOnly
    }
}

extension Lantern.Lens {
    func wrongOwnerNestedOnly() -> Int {
        nestedOnly
    }
}

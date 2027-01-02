public struct Lantern {
    var brightness = 1
    public var color = "amber"
    var shadowedLocal = 2
    var shadowedParam = 3
    var internalCrossModule = 4
    var unimportedModule = 5
    private var secret = 6
    var nestedOnly = 9
    var spare = 0

    public struct Lens {
        var focus = 1
        var outerOnly = 2
    }
}

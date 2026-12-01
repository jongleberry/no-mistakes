package example

class CallbackHolder {
    var callback: () -> Int = { 0 }
        set(setterOnly) {
            check(setterOnly() == 0)
            field = setterOnly
        }

    var another: () -> Int = { 0 }
        set(setterReach) {
            check(setterReach() == 0)
            field = setterReach
        }

    fun outside() = setterReach()
}

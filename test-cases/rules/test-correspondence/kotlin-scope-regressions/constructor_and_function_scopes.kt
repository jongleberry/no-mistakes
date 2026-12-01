package example

open class Parent(value: Int)

class Primary(
    initializeOnly: () -> Int,
    memberReach: () -> Int,
    delegateOnly: () -> Lazy<Int>,
    val propertyOnly: () -> Int,
) : Parent(initializeOnly()) {
    val snapshot = initializeOnly()
    val delegated by delegateOnly()

    init {
        check(initializeOnly() == memberReach())
    }

    fun outside() = memberReach() + propertyOnly()
}

class Secondary {
    constructor(secondaryReach: () -> Int, secondaryOnly: () -> Int) {
        check(secondaryReach() == secondaryOnly())
    }

    fun outside() = secondaryReach()
}

fun withAnonymous() {
    val inner = fun(anonymousReach: () -> Int, anonymousOnly: () -> Int) {
        check(anonymousReach() == anonymousOnly())
    }
    check(anonymousReach() == 1)
}

package mural

class Locked {
    private fun paint(value: String) = value
    protected val color = "hidden"
}
class Counter {
    fun paint(value: Int) = value
}
class Panel {
    fun paint(value: String) = value
    fun title() = "inside"
    val color = "inside"
}
class Card

class Failure : Exception()
class Canvas
class Outer {
    class Canvas { fun title() = "nested" }
}
open class Parent {
    protected open fun title() = "parent"
}
class Derived : Parent() {
    override fun title() = "child"
}
class Frame
class Border
class Container {
    object Frame { fun title() = "object" }
    fun local() {
        class Border { fun title() = "local" }
    }
}

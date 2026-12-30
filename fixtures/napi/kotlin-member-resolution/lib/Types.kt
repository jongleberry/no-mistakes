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

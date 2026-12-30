package mural

class Palette
fun Locked.paint(value: String) = value.uppercase()
fun Counter.paint(value: String) = value.uppercase()
val Locked.color get() = "blue"
fun Card.title() = "card"
fun Panel?.title() = "optional"
fun String.frame() = "[$this]"

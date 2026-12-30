package paint

class Tint
fun String.shade() = length
val String.gloss get() = length
operator fun Ink.plus(other: Ink) = Ink(amount + other.amount)

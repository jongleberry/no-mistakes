package mural

class Palette
fun Locked.paint(value: String) = value.uppercase()
fun Counter.paint(value: String) = value.uppercase()
val Locked.color get() = "blue"
fun Card.title() = "card"
fun Panel?.title() = "optional"
fun String.frame() = "[$this]"
fun Failure.title() = "caught"
fun Canvas.title() = "canvas"
fun Derived.title() = "extension"
fun Swatch.paint(value: String) = value
fun Swatch.paint(value: Int) = value
fun Swatch.paint(value: Char) = value
fun Frame.title() = "frame"
fun Border.title() = "border"

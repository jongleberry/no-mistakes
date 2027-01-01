package paint

val String.gloss get() = Tint().blue
infix fun String.blend(other: String) = Tint().blue
object Palette {
    fun String.coat() = Tint().blue
}
class Brush {
    companion object {
        fun String.trace() = Tint().blue
    }
}
fun String.shade(opacity: Int, count: Int) = Tint().blue
private fun String.secret() = Tint().blue
fun mixed.Tile.shade(alpha: Int, coats: Int) = Tint().blue

package mixed
import paint.*
class Tile {
    fun shade() = true
}
class MemberTest {
    @kotlin.test.Test fun verify() {
        val first = Tile()
        val tile = Tile()
        val other: Tile? = tile
        val copy = Tile()
        val second: Tile = tile
        check(tile.shade() && Tile().shade() && copy.shade())
        check(first.shade() && second.shade() && other?.shade() != false)
    }
}

package mixed
import paint.*
class Tile {
    fun shade() = true
}
class MemberTest(private val first: Tile) {
    fun verify(tile: Tile, other: Tile?) {
        val copy = Tile()
        val second: Tile = tile
        check(tile.shade() && Tile().shade() && copy.shade())
        check(first.shade() && second.shade() && other?.shade() != false)
    }
}

package ops
class OrdinaryMarker
fun Value.equals(other: Value) = false
fun Value.toString() = "unused"
operator fun Value.times(other: Value) = other

package ops
class NextMarker
operator fun Cursor.next(): Int { ready = false; return 1 }

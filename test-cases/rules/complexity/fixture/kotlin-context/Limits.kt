context(limit: Int)
fun clampRows(count: Int): Int {
    val remaining = limit - count
    if (remaining < 0) {
        return limit
    }
    return count
}

context(limit: Int)
fun clampColumns(count: Int): Int {
    val remaining = limit - count
    if (remaining < 0) {
        return limit
    }
    return count
}

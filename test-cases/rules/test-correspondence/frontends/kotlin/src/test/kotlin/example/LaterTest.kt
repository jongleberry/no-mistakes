package example

fun testsLater() {
    when (val later = later()) {
        else -> check(later == 4)
    }
    val later = 1
    check(later == 1)
}

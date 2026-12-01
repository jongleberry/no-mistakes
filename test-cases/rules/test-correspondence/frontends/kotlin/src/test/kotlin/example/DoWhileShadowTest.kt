package example

fun testDoWhileShadow() {
    do {
        val loopFlag = { false }
    } while (loopFlag())
}

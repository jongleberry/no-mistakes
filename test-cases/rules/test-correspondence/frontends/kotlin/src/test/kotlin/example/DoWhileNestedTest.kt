package example

fun testDoWhileNested() {
    do {
        if (true) {
            val nestedFlag = { false }
        }
    } while (nestedFlag())
}

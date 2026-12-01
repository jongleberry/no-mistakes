package example

fun testAfter() {
    do {
        val afterFlag = { false }
    } while (afterFlag())
    afterFlag()
}

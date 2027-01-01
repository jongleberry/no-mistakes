package mural

import kotlin.test.Test

class DestructureTest {
    @Test fun verify() {
        val item = Panel()
        if (item is Panel) {
            val (item, _) = Card() to 1
            check(item.title() == "card")
        }
    }
}

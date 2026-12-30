package mural

import kotlin.test.Test

class WhenTest {
    @Test fun verify() {
        val item = Panel()
        when (val item = Card()) {
            else -> check(item.title() == "card")
        }
    }
}

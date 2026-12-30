package mural

import kotlin.test.Test

class CatchTest {
    @Test fun verify() {
        val item = Panel()
        try { throw Failure() } catch (item: Failure) {
            check(item.title() == "caught")
        }
    }
}

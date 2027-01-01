package factory

import kotlin.test.Test
import mural.Card
import mural.title

class Panel(val n: Int) { fun title() = "member" }
private fun Panel() = Card()

class FactoryTest {
    @Test fun verify() {
        check(Panel().title() == "card")
        val item = Panel()
        check(item.title() == "card")
    }
}

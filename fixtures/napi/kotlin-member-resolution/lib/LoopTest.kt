package mural
import kotlin.test.Test
class LoopTest {
    @Test fun verify() {
        val item = Panel()
        for (item in listOf(Card())) check(item.title() == "card")
    }
}

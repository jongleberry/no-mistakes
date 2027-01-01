package mural
import kotlin.test.Test
class LambdaTest {
    @Test fun verify() {
        val item = Panel()
        listOf(Card()).forEach { item -> check(item.title() == "card") }
    }
}

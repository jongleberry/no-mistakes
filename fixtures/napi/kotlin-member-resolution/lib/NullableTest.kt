package mural
import kotlin.test.Test
class NullableTest {
    @Test fun verify() {
        val item: Panel? = Panel()
        check(item.title() == "optional")
    }
}

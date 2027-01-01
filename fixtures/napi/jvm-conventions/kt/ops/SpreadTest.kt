package ops
import kotlin.test.Test
class SpreadTest {
    @Test fun verify() {
        with(Value()) { check(listOf(*words).size == 1) }
    }
}

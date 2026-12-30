package ops
import kotlin.test.Test
class ForPairTest {
    @Test fun verify() {
        for ((_, second) in listOf(Value())) check(second == 1)
    }
}

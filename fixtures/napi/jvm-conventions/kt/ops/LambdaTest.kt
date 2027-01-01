package ops
import kotlin.test.Test
class LambdaTest {
    @Test fun verify() {
        listOf(Value()).forEach { (_, second) -> check(second == 1) }
    }
}

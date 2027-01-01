package ops
import kotlin.test.Test
class ComparisonTest {
    @Test fun verify() {
        check(Value(1) < Value(2))
    }
}

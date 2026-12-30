package ops
import kotlin.test.Test
class MutableTest {
    @Test fun verify() {
        var score by Value()
        score = 3
        check(score == 3)
    }
}

package ops
import kotlin.test.Test
class LoopTest {
    @Test fun verify() {
        var count = 0
        for (item in Value()) count += item
        check(count == 1)
    }
}

package outside
import kotlin.test.Test
class OutsideTest {
    @Test fun verify() {
        val answer by lazy { 1 }
        for ((_, b) in listOf(0 to 1)) check(b == answer)
    }
}

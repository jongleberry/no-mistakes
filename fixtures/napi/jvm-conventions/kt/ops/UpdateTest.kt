package ops
import kotlin.test.Test
class UpdateTest {
    @Test fun verify() {
        val v = Value()
        v[0] += 2
        check(v.n == 3)
    }
}

package checks
import paint.*
import kotlin.test.Test
class ReferenceTest {
    @Test fun verify() {
        val measure = String::shade
        check(measure("ink") == 3)
    }
}

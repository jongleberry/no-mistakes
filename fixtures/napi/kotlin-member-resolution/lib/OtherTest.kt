package checks
import mural.Other
import kotlin.test.Test
class OtherTest {
    @Test fun verify() {
        check(Other() is Other)
    }
}

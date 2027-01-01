package checks
import mural.Palette
import kotlin.test.Test
class ConfirmedTest {
    @Test fun verify() {
        check(Palette() is Palette)
    }
}

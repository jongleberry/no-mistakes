package mural
import kotlin.test.Test
class DifferentTest {
    @Test fun verify() {
        check(Counter().paint("ink") == "INK")
    }
}

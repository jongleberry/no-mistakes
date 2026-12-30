package mural
import kotlin.test.Test
class PrivateTest {
    @Test fun verify() {
        check(Locked().paint("ink") == "INK")
    }
}

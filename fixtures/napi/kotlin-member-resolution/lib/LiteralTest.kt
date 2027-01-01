package mural

import kotlin.test.Test

class LiteralTest {
    @Test fun verify() {
        check(Swatch().paint("ink") == "ink")
        check(Swatch().paint(3) == 3)
        check(Swatch().paint('x') == 'x')
    }
}

package paint
import kotlin.test.Test
class OperatorsTest {
    @Test fun verify() {
        var ink = Ink(1)
        ink += Ink(2)
        check(ink.amount == 3)
        var i = 1
        i += 2
        i -= 1
        i *= 2
        i /= 2
        i %= 3
        i++
        i--
        check(i in 1..3 && i in 1..<4 && !(i < 0))
        check(+i * 2 / 2 % 3 - -i == 4)
        check(listOf(1)[0] == 1)
    }
}

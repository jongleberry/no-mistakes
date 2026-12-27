import org.junit.jupiter.api.Test
import org.junit.jupiter.api.Disabled

@Disabled
class MathTest {
    @Test
    fun first() {
        check(score() == 42)
    }

    @Test
    fun second() {
        check(score() == 42)
    }
    @Test fun add() = a + b
    @Test fun subtract() = a - b
}

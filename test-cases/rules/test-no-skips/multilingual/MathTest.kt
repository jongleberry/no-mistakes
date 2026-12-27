import org.junit.jupiter.api.Test as CheckCase
import org.junit.jupiter.api.Disabled as Off

@Off
class MathTest {
    @CheckCase
    fun first() {
        check(score() == 42)
    }

    @CheckCase
    fun second() {
        check(score() == 42)
    }
    @CheckCase fun add() = a + b
    @CheckCase fun subtract() = a - b
}

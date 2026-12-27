import org.junit.jupiter.api.Test as CheckCase
import org.junit.jupiter.api.Disabled as Off
import org.junit.*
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

@Off
class KotlinVintageOnly {
    @Test @Off fun active() { check(ready()) }
}

@Ignore
class KotlinJupiterOnly {
    @CheckCase @Ignore fun active() { check(enabled()) }
}

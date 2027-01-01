package ops
import example.LocalRunner as SpringRunner
@org.junit.runner.RunWith(SpringRunner::class)
abstract class ForeignTest {
    @kotlin.test.Test fun inherited() = check(true)
}

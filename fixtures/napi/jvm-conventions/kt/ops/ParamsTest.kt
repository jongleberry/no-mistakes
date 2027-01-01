package ops
import org.junit.runners.Parameterized as Cases
@org.junit.runner.RunWith(Cases::class)
abstract class ParamsTest {
    @kotlin.test.Test fun inherited() = check(true)
}

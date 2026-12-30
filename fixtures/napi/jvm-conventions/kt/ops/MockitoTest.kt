package ops
import org.mockito.junit.MockitoJUnitRunner
@org.junit.runner.RunWith(MockitoJUnitRunner::class)
abstract class MockitoTest {
    @kotlin.test.Test fun inherited() = check(true)
}

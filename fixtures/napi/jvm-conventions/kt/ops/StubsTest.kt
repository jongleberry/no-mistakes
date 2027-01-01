package ops
import org.mockito.junit.MockitoJUnitRunner as Mock
@org.junit.runner.RunWith(Mock.StrictStubs::class)
abstract class StubsTest {
    @kotlin.test.Test fun inherited() = check(true)
}

package ops
import org.mockito.junit.MockitoJUnitRunner.Strict as Hard
@org.junit.runner.RunWith(Hard::class)
abstract class StrictTest {
    @kotlin.test.Test fun inherited() = check(true)
}

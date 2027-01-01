package ops
import org.robolectric.RobolectricTestRunner as Robot
@org.junit.runner.RunWith(Robot::class)
abstract class RobotTest {
    @kotlin.test.Test fun inherited() = check(true)
}

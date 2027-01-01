package ops
import org.junit.platform.runner.JUnitPlatform as Platform
@org.junit.runner.RunWith(Platform::class)
abstract class PlatformTest {
    @kotlin.test.Test fun inherited() = check(true)
}

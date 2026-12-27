import org.junit.jupiter.api.*

class ServiceTest {
    @BeforeEach @Disabled fun prepare() { verifyReady() }
    @Test fun ready() { verifyReady() }
}

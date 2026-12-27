import org.junit.jupiter.api.*;

class SetupTest {
    @BeforeEach @Disabled void prepare() { verifyReady(); }
    @Test void ready() { verifyReady(); }
}

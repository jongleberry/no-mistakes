import org.junit.jupiter.api.*;

class LocalTest {
    @interface Disabled {}
    @Test @Disabled void active() { verify(local()); }
    @Test @org.junit.jupiter.api.Disabled void offline() { verify(remote()); }
}

class OtherTest {
    @Test @Disabled void disabled() { verify(other()); }
}

package base;
@SpringBootTest
public abstract class BaseTest {
    static class Placeholder<T> {}
    @org.junit.Test public void amount() { org.junit.Assert.assertEquals(1, Rate.n()); }
}

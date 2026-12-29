package nested;
public class Outer {
    public static class Hook implements org.junit.jupiter.api.extension.BeforeEachCallback {
        public void beforeEach(org.junit.jupiter.api.extension.ExtensionContext context) {}
    }
}

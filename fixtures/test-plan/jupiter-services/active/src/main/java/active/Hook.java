package active;
import support.Clock;
public class Hook implements org.junit.jupiter.api.extension.BeforeEachCallback {
    public void beforeEach(org.junit.jupiter.api.extension.ExtensionContext context) { Clock.reset(); }
}

import org.junit.Test;
import org.junit.Ignore;

class MathTest {
    @Test @Ignore public void first() { verify(score()); }
    @Test public void second() { verify(score()); }
}

@Ignore
class JupiterOnly {
    @org.junit.jupiter.api.Test @Ignore public void active() { verify(ready()); }
}

@org.junit.jupiter.api.Disabled
class VintageOnly {
    @Test @org.junit.jupiter.api.Disabled public void active() { verify(enabled()); }
}

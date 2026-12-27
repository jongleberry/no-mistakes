import org.junit.jupiter.api.Disabled;
import org.junit.jupiter.api.RepeatedTest;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

@org.junit.Ignore
class LegacySuite {
    @org.junit.Test public void oldTest() {}
}

class DisabledTest {
    @Disabled @RepeatedTest(3) void repeat() {}
    @Disabled @ParameterizedTest @ValueSource(ints = {1}) void parameters(int number) {}
}

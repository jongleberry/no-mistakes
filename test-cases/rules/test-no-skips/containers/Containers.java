import org.junit.jupiter.api.*;

@Disabled class Outer {
    @Nested class Inner {
        @Test void run() { runTest(); }
    }
}
class Parent {
    @Test void inherited() { verify(); }
}
@Disabled class Child extends Parent {}
@Disabled class Unknown extends External {}
@Disabled class Helper {
    static class Independent {
        @Test void enabled() { verifyEnabled(); }
    }
}
class Generated {
    @Disabled @TestTemplate void template() { runTemplate(); }
    @Disabled @TestFactory java.util.List<DynamicTest> generated() { return tests(); }
}

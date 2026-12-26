package market;

import static orchard.Pear.COUNT;

class StaticTest {
    @org.junit.jupiter.api.Test
    void checksCount() {
        org.junit.jupiter.api.Assertions.assertEquals(4, COUNT);
    }
}

package market;

import static orchard.Pear.Seed.SIZE;

class NestedStaticTest {
    @org.junit.jupiter.api.Test
    void checksSeed() {
        org.junit.jupiter.api.Assertions.assertEquals(2, SIZE);
    }
}

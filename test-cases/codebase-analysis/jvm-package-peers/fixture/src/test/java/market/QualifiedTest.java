package market;

class QualifiedTest {
    @org.junit.jupiter.api.Test
    void checksSeed() {
        org.junit.jupiter.api.Assertions.assertNotNull(new orchard.Pear.Seed());
    }
}

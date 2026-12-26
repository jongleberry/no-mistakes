package market;

import orchard.Ripe;

@Ripe
class RipeImportTest {
    @org.junit.jupiter.api.Test
    void annotationType() {
        org.junit.jupiter.api.Assertions.assertTrue(Ripe.class.isAnnotation());
    }
}

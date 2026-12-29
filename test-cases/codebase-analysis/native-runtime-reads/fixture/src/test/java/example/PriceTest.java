package example;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import org.junit.Test;
import static org.junit.Assert.assertEquals;

public class PriceTest {
    @Test
    public void amountMatches() throws IOException {
        try (var input = getClass().getResourceAsStream("/value.txt")) {
            String text = new String(input.readAllBytes(), StandardCharsets.UTF_8);
            assertEquals(1, Integer.parseInt(text.trim()));
        }
    }
}

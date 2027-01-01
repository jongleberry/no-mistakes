package annotated;
@SpringBootTest
public class NestedTest {
    @Nested abstract class Base { @Test void inherited() {} }
    @Nested class Child extends Base {}
}

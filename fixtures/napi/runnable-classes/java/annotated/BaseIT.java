package annotated;
@SpringBootTest(properties = {"app.name=Suite"})
// Both extensions apply to the concrete tests.
@ExtendWith(SpringExtension.class)
@Testcontainers /* integration */ abstract public class BaseIT {
    static class Placeholder {}
    @Nested class Group { @Test void nested() {} }
    @Test void inherited() {}
}

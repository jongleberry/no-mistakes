package annotated;
@SpringBootTest
public abstract class ContainerTest {
    static class IndependentTest { @Test void direct() {} }
}

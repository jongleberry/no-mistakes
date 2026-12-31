public class GreetingTests {
    [Xunit.Fact]
    public void ReadsGreeting() => Xunit.Assert.Equal("Hello", Labels.Text.Greeting);
}

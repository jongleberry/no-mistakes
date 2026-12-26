using Xunit;

namespace Greet.Tests;

public class GreetingTests
{
    [Fact]
    public void Text() => Assert.Equal("hello", Greeting.Text());
}

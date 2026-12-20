using App;
using Xunit;

namespace App.Tests;

public class GreeterTests
{
    [Fact]
    public void FormatsGreeting()
    {
        var greeter = new Greeter();
        Assert.Equal("world", greeter.FormatGreeting("world"));
    }
}

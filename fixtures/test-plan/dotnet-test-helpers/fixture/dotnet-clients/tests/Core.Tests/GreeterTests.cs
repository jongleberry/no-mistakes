using Company.Core;
using Xunit;

namespace Company.Core.Tests;

public partial class GreeterTests
{
    [Fact]
    public void Works()
    {
        var greeter = new Greeter();
        Assert.Equal("hello world", greeter.Greet(Input()));
        Assert.NotEmpty(ContractPaths.Default);
    }
}

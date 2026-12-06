using Xunit;

namespace App.Tests;

public class BetaTests
{
    [Fact]
    public void Beta_value()
    {
        Assert.Equal(42, Value.Number);
    }
}

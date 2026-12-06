using Xunit;

namespace App.Tests;

public class AlphaTests
{
    [Fact]
    public void Alpha_value()
    {
        Assert.Equal(42, Value.Number);
    }
}

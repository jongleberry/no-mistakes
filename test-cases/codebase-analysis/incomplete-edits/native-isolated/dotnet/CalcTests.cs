using Xunit;

namespace Calc.Tests;

public class CalcTests
{
    [Fact]
    public void Calc()
    {
        Assert.Equal(7, 3 + 4);
    }
}

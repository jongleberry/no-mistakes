using Lib;
using Xunit;

namespace Tests;

public class PriceTests
{
    [Fact]
    public void Totals() => Assert.Equal(1, new Price().Total());
}

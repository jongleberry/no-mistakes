using Lib;
using Xunit;

namespace Unit;

public class OrderTests
{
    [Fact]
    public void Totals() => Assert.Equal(1, new Order().Total());
}

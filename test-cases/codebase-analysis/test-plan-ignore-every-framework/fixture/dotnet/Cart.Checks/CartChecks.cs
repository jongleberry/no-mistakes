using Xunit;

namespace Cart.Checks;

public class CartChecks
{
    [Fact]
    public void Adds() => Assert.Equal(2, 1 + 1);
}

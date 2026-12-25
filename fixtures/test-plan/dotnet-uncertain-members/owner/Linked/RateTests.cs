using Lib;
using Xunit;

namespace Linked;

public class RateTests
{
    [Fact]
    public void Values() => Assert.Equal(1, new Rate().Value());
}

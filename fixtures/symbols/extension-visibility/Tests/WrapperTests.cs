using Xunit;
namespace Meters.Tests;
public class WrapperTests
{
    [Fact]
    public void ReadsThroughWrapper() => Assert.Equal(7, new Wrapper().Read());

    [Fact]
    public void IgnoresPrivateMethod() => Assert.Equal(42, new External().Run(new Gauge()));
}

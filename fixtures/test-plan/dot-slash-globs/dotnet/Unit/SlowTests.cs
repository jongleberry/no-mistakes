using Xunit;

public class SlowTests
{
    [Fact]
    public void Waits() => Assert.True(true);
}

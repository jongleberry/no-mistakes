using Pottery;
using Xunit;

public class WheelTests
{
    [Fact]
    public void TurnStampsClay()
    {
        var sample = new Sample();
        new Wheel(sample).Turn();
        Assert.True(sample.Dry);
    }

    private sealed class Sample : IClay
    {
        public bool Dry { get; private set; }
        public void Stamp<T>(T pattern) => Dry = true;
    }
}

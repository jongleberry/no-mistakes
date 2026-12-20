using Xunit;

public class DupTests
{
    [Fact]
    public void First()
    {
        var a = 1;
        var b = a + 2;
        Assert.Equal(3, b);
    }

    [Fact]
    public void Second()
    {
        var a = 1;
        var b = a + 2;
        Assert.Equal(3, b);
    }

    [Theory]
    [InlineData(1)]
    public void Parameterized(int v)
    {
        var a = 1;
        var b = a + 2;
        Assert.Equal(3, b);
    }

    private void Helper()
    {
        var a = 1;
        var b = a + 2;
        Assert.Equal(3, b);
    }
}

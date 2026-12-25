using Shared;
using Xunit;

public class ReportTests
{
    [Fact]
    public void Hours() => Assert.Equal(2, new Report().Hour());
}

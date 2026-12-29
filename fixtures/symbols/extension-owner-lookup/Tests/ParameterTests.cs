using Xunit;
namespace Checks;
public class ParameterTests
{
    [Fact]
    public void Reads() => Assert.Equal(42, new Home.Parameter().Run(new Home.Widget()));
}

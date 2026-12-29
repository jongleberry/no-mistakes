using Tools;
using Xunit;
namespace Checks;
public class ConditionalTests
{
    [Fact]
    public void Reads()
    {
#if DEBUG
        Assert.Equal(42, new object().Read());
#endif
    }
}

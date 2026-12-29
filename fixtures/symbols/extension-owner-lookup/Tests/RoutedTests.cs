using Xunit;
namespace Checks;
public class RoutedTests
{
    [Fact]
    public void ReadsViaThis() => Assert.Equal(42, new Home.Widget().Run());

    [Fact]
    public void ReadsViaParent() => Assert.Equal(42, new Home.Child.ChildReader().Run(new Home.Widget()));
}

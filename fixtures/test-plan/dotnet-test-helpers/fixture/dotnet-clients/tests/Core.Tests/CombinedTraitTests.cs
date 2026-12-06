using Xunit;

namespace Company.Core.Tests;

public class CombinedTraitTests
{
    [Fact, Trait("Category", "Unit")]
    public void Combined_attribute_test_is_discovered()
    {
        Assert.True(true);
    }
}

using Xunit;

namespace Company.Core.Tests;

public class NestedBracketAttrTests
{
    [Tag(new[] { "smoke" }), Theory]
    [InlineData(1)]
    public void Theory_after_array_initializer_attribute_works(int value)
    {
        Assert.Equal(1, value);
    }
}

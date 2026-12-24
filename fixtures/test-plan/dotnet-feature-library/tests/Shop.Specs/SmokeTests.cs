using Shop;
using Xunit;

namespace Shop.Specs;

public class SpecsSmokeTests
{
    [SkippableFact]
    public void Tax()
    {
        Price.WithTax(1);
    }
}

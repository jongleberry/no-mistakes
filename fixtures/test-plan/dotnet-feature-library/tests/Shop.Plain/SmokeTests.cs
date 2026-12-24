using Shop;
using Xunit;

namespace Shop.Plain;

public class PlainSmokeTests
{
    [SkippableFact]
    public void Tax()
    {
        Price.WithTax(1);
    }
}

using Xunit;

public class PriceApiTests
{
    [SkippableFact]
    public void ReturnsTax()
    {
    }

    [SkippableTheory]
    [InlineData(10)]
    public void ReturnsTaxFor(int net)
    {
    }
}

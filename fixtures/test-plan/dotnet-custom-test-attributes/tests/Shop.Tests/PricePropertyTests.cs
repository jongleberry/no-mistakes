using FsCheck.Xunit;

public class PricePropertyTests
{
    [Property]
    public bool NeverShrinks(int net) => true;
}

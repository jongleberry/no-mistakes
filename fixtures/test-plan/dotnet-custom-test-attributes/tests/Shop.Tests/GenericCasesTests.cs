namespace Shop.Tests;

public class GenericCasesTests
{
    [Cases<int>]
    public void Works(int n)
    {
    }
}

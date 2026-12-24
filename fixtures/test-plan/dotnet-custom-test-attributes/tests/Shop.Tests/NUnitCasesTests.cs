using NUnit.Framework;

namespace Shop.Tests;

public class NUnitCasesTests
{
    [TestCase<int>(1)]
    public void Works<T>(T value)
    {
    }
}

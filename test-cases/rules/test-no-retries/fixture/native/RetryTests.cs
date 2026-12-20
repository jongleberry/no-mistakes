using NUnit.Framework;

public class RetryTests
{
    [Test]
    [Retry(3)]
    public void NunitRetried() {}

    [FakeAttr]
    [MyLib.Retry(3)]
    public void NonNunitIgnored() {}
}

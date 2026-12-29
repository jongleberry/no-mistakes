using NUnit.Framework;

public class RetryTests
{
    [Test]
    [Retry(3)]
    public void NunitRetried() {}

    [Test, Retry(1)]
    public void RunsOnce() {}

    [Test, Retry(0)]
    public void NeverRuns() {}

    [Test]
    public void WithoutRetry() {}

    [FakeAttr]
    [MyLib.Retry(3)]
    public void NonNunitIgnored() {}
}

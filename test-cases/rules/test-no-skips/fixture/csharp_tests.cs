using Xunit;
using NUnit.Framework;
using Microsoft.VisualStudio.TestTools.UnitTesting;
using MyFact = Xunit.FactAttribute;

public class SkippedTests
{
    [Fact(Skip = "broken")]
    public void XunitFactSkip() {}

    [Theory(Skip = "pending")]
    public void XunitTheorySkip() {}

    [MyFact(Skip = "aliased")]
    public void XunitAliasedSkip() {}

    [NUnit.Framework.Ignore("later")]
    public void NunitIgnore() {}

    [Microsoft.VisualStudio.TestTools.UnitTesting.Ignore]
    public void MstestIgnore() {}

    [MyAttr(Skip = "not a test attribute")]
    public void FakeSkipAttribute() {}

    [Fact]
    public void RunsNormally() {}

    [Test]
    public void RequiresFeature() { Assume.That(false); }

    [Test]
    public void CheckAvailability() { if (!Available()) Assert.Ignore("offline"); }
    [Fact(Skip = null)]
    public void EnabledFact() {}
}

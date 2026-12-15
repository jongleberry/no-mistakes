using NUnit.Framework;

namespace ConditionalLocal
{
#if CUSTOM
    using SetUpFixture = System.ObsoleteAttribute;
    using SetUpFixtureAttribute = System.ObsoleteAttribute;
#else
    [SetUpFixture]
    public class InitializeNamespace {}
#endif

    public class LocalChecks
    {
        [Test] public void Runs() {}
    }
}

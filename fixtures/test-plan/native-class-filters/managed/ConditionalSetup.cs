using NUnit.Framework;

namespace Conditional
{
#if DEBUG
    [SetUpFixture]
#endif
    public class InitializeNamespace {}

    public class ConditionalChecks
    {
        [Test] public void Runs() {}
    }
}

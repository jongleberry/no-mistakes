using NUnit.Framework;
using Setup = NUnit.Framework.SetUpFixtureAttribute;

namespace Aliased
{
    [Setup]
    public class InitializeNamespace
    {
    }

    public class AliasedChecks
    {
        [Test] public void Runs() {}
    }
}

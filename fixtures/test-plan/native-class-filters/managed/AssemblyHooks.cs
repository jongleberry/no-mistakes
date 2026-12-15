using Microsoft.VisualStudio.TestTools.UnitTesting;
using Start = Microsoft.VisualStudio.TestTools.UnitTesting.AssemblyInitializeAttribute;
[TestClass]
public class AssemblyHooks {
    [Start] public static void Init(TestContext context) {}
    [AssemblyCleanup] public static void Cleanup() {}
    [TestMethod] public void Runs() {}
}

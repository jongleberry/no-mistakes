using AppLib;

namespace AppLib.Tests;

public class AppTests
{
    public void CoversTypes()
    {
        _ = new TestOnlyBuilder().Build();
        _ = new InternalTestFixture().Seed();
        _ = new ProductionService().Run();
        _ = new SameFileHelper().Help();
        _ = new PlatformEntry().Start();
        _ = new SuppressedType().Seam();
        Program.Main();
    }
}

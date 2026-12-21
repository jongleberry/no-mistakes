namespace AppLib;

public class TestOnlyBuilder
{
    public int Build() => 1;
}

internal class InternalTestFixture
{
    public int Seed() => 2;
}

public class ProductionService
{
    public int Run() => new SameFileHelper().Help() + new FilePrivateType().Local();
}

public class SameFileHelper
{
    public int Help() => 3;
}

public class PlatformEntry
{
    public int Start() => 4;
}

// no-mistakes-disable-next-line production-exports-only-used-by-tests -- intentional test seam
public class SuppressedType
{
    public int Seam() => 5;
}

public class UnusedType
{
    public int Idle() => 6;
}

file class FilePrivateType
{
    public int Local() => 7;
}

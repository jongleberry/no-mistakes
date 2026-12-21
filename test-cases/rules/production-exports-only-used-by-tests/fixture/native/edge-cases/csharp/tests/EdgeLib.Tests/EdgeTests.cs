using BlockNs;
using AliasRec = BlockNs.RecordTestOnly;

namespace EdgeLib.Tests;

public class EdgeTests
{
    public void Check()
    {
        _ = new PartialTestOnly().Part2();
        _ = InternalEnum.A;
        _ = new AliasRec(1);
        ActionTestOnly? fn = null;
        _ = fn;
    }
}

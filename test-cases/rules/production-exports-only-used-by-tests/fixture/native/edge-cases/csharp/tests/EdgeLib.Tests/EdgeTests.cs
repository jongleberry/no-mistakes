using BlockNs;
using staticdata;
using globaldata;
using usingdata;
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
        _ = new StaticPrefixProd();
        _ = new GlobalPrefixProd();
        _ = new UsingPrefixProd();
    }
}

using static BlockNs.StaticProd;
using staticdata;
using globaldata;
using usingdata;
using static_alias = staticdata.StaticPrefixProd;

namespace OtherNs
{
    [BlockNs.CustomTag]
    public class ProdUser : BlockNs.QualifiedProd
    {
        public GlobalAlias Make() => new GlobalAlias();
        public int Read() => V;
        public StaticPrefixProd MakeStatic() => new StaticPrefixProd();
        public GlobalPrefixProd MakeGlobal() => new GlobalPrefixProd();
        public UsingPrefixProd MakeUsing() => new UsingPrefixProd();
        public static_alias MakeAlias() => new static_alias();
    }
}

namespace BlockNs
{
    public partial class PartialTestOnly
    {
        public int Part2() => 2;
    }
}

using static BlockNs.StaticProd;

namespace OtherNs
{
    [BlockNs.CustomTag]
    public class ProdUser : BlockNs.QualifiedProd
    {
        public GlobalAlias Make() => new GlobalAlias();
        public int Read() => V;
    }
}

namespace BlockNs
{
    public partial class PartialTestOnly
    {
        public int Part2() => 2;
    }
}

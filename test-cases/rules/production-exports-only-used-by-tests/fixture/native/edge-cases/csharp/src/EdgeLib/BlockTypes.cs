global using BlockNs;
global using GlobalAlias = BlockNs.AliasedProd;
using System.Runtime.CompilerServices;

[assembly: InternalsVisibleTo("EdgeLib.Tests")]

namespace BlockNs
{
    public struct AliasedProd {}
    public static class StaticProd { public static int V => 1; }
    public interface QualifiedProd {}
    public class CustomTagAttribute : System.Attribute {}
    public partial class PartialTestOnly {}
    internal enum InternalEnum { A }
    public record RecordTestOnly(int X);
    public delegate void ActionTestOnly();
}

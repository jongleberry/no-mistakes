global using Linked.Helpers;
public class Shared {
    internal static int LinkedRead() => 1;
}
namespace Linked.Helpers {
    public static class Extensions {
        internal static int LinkedLength(this string value) => value.Length;
    }
}

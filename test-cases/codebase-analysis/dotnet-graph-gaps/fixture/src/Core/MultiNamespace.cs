namespace Core.Alpha
{
    public class AlphaItem
    {
        public string Describe(string name)
        {
            var raw = """
namespace FakeNs;
using FakeUsing;
public void FakeMethod() {}
""";
            return $"value: {HelperCall(name)} {raw.Length}";
        }

        public string HelperCall(string name) => name;
    }
}

namespace Core.Beta
{
    public class BetaItem {}
}

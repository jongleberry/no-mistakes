using CustomAlias = Custom.Diagnostics;

namespace Unrelated
{
    public class Sample
    {
        [CustomAlias.SuppressMessage("Design", "CA1001")]
        [Other.CustomAttr("Design", "CA1001")]
        public void Run() {}
    }
}

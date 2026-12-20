using System.Diagnostics.CodeAnalysis;

namespace ArgPositions
{
    public class Sample
    {
        [SuppressMessage(category: "Design", @checkId: "CA1001")]
        [SuppressMessage(@checkId: "CA1001", category: "Design")]
        [SuppressMessage(category: "Design", "CA1001")]
        [SuppressMessage(@category: "Design", "CA1001", Justification = "ok")]
        [SuppressMessage("Design", "CA9999", Justification = "CA1001")]
        public void Run() {}
    }
}

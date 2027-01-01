using static Dock.Tools;
namespace Dock;
public static class Tools { public static void Ring() {} }
public class MarkAttribute : System.Attribute {}
[MarkAttribute]
public class Child {
    public Child Next { get; set; }
    public void Reset() {}
    public void Chain() {}
    public void Indexed() {}
    public void Named() {}
    public void Callback() {}
    /// <see cref="Idle"/>
    public void Idle() {}
    private static void Accept(System.Action callback) {}
    public void Run(Child child, Child[] items, Dock.Parcel parcel) {
        child?.Reset();
        child?.Next?.Chain();
        items?[0]?.Indexed();
        _ = nameof(Named);
        Accept(Callback);
        Ring();
    }
}
public class Parcel {}

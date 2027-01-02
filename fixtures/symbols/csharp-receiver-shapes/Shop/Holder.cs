namespace Shop.Core;

public class Holder
{
    public Jar InnerField = new();
    public Jar InnerProperty { get; } = new();
}

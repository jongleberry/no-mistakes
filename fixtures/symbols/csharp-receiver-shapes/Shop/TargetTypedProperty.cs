using Shop.Core;

namespace Shop.Use;

public class TargetTypedProperty
{
    private Jar Inner { get; } = new();

    public void Run()
    {
        Inner.Seal();
    }
}

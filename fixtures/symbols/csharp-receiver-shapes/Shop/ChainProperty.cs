using Shop.Core;

namespace Shop.Use;

public class ChainProperty
{
    public void Run(Holder box)
    {
        box.InnerProperty.Seal();
    }
}

using Shop.Core;

namespace Shop.Use;

public class ChainField
{
    public void Run(Holder box)
    {
        box.InnerField.Seal();
    }
}

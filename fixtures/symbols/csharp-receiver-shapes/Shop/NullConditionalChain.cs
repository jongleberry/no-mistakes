using Shop.Core;

namespace Shop.Use;

public class NullConditionalChain
{
    public void Run(Holder? box)
    {
        box?.InnerField?.Seal();
        box?.InnerProperty?.Seal();
    }
}

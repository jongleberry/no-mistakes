using Shop.Core;

namespace Shop.Use;

public class NullConditionalLocal
{
    public void Run(Jar? jar)
    {
        jar?.Seal();
    }
}

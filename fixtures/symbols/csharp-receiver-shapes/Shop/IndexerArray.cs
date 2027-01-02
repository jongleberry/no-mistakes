using Shop.Core;

namespace Shop.Use;

public class IndexerArray
{
    public void Run(Jar[] jars)
    {
        jars[0].Seal();
    }
}

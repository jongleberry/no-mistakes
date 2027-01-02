using Shop.Core;

namespace Shop.Use;

public class ForeachArray
{
    public void Run(Jar[] jars)
    {
        foreach (var jar in jars)
        {
            jar.Seal();
        }
    }
}

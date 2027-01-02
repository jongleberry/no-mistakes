using System.Collections.Generic;
using Shop.Core;

namespace Shop.Use;

public class ForeachEnumerable
{
    public void Run(IEnumerable<Jar> jars)
    {
        foreach (var jar in jars)
        {
            jar.Seal();
        }
    }
}

using System.Collections.Generic;
using Shop.Core;

namespace Shop.Use;

public class ForeachList
{
    public void Run(List<Jar> jars)
    {
        foreach (var jar in jars)
        {
            jar.Seal();
        }
    }
}

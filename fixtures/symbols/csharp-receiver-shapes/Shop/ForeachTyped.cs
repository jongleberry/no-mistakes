using System.Collections.Generic;
using Shop.Core;

namespace Shop.Use;

public class ForeachTyped
{
    public void Run(List<Jar> jars)
    {
        foreach (Jar jar in jars)
        {
            jar.Seal();
        }
    }
}

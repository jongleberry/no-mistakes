using System.Collections.Generic;
using Shop.Core;

namespace Shop.Use;

public class IndexerList
{
    public void Run(List<Jar> jars)
    {
        jars[0].Seal();
    }
}

using System.Collections.Generic;
using Shop.Core;

namespace Shop.Use;

public class IndexerDictionary
{
    public void Run(Dictionary<string, Jar> map)
    {
        map["a"].Seal();
    }
}

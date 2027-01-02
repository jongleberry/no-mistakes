using System.Collections.Generic;
using Review.Core;

namespace Review.Use;

public class DictionaryForeach
{
    public void Run(Dictionary<string, Jar> map)
    {
        foreach (var entry in map)
        {
            entry.Value.Seal();
            entry.ToString();
        }
    }
}

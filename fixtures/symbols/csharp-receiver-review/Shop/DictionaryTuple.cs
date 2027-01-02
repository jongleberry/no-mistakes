using Review.Core;

namespace Review.Use;

public class DictionaryTuple
{
    public string Read(System.Collections.Generic.Dictionary<Jar, (int, string Label)> items, Jar key)
        => items[key].Label;
}

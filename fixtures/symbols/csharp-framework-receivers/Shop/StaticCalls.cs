using System;

namespace Shop;

public class StaticCalls
{
    public void Read(string text)
    {
        _ = string.Join(",", "a", "b");
        _ = String.Join(",", "a", "b");
        _ = System.String.Join(",", "a", "b");
        _ = global::System.String.Join(",", "a", "b");
        _ = string.Format("{0}", text);
        _ = int.Parse(text);
        _ = System.Int32.Parse(text);
        _ = int.TryParse(text, out _);
    }
}

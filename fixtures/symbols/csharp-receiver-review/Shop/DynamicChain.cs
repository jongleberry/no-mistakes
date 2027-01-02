using Review.Core;

namespace Review.Use;

public class DynamicChain
{
    public dynamic Item { get; set; }

    public string Read() => this.Item.Label;
}

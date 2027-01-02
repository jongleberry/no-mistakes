using Review.Core;

namespace Review.Use;

public class ChainGroup
{
    public Jar Inner { get; } = new();

    public System.Action Read(ChainGroup box) => box.Inner.Seal;
}

using Review.Core;

namespace Review.Use;

public class ConditionalRead
{
    public string? Read(ChainGroup? box) => box?.Inner?.Label;
}

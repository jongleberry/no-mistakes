using Review.Core;

namespace Review.Use;

public class CommentedChain
{
    public void Run(ChainGroup box) => box /* chain */ ?.Inner?.Seal();
}

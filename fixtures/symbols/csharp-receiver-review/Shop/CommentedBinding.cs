using Review.Core;

namespace Review.Use;

public class CommentedBinding
{
    public void Run(Jar jar) => jar /* binding */ ?.Seal();
}

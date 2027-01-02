using Review.Core;

namespace Review.Use;

public class CommentedReceiver
{
    public void Run(Jar jar) => (/* receiver */ jar).Seal();
}

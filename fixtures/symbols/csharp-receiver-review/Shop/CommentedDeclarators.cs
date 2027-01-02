using Review.Core;

namespace Review.Use;

public class CommentedDeclarators
{
    public void Run()
    {
        var jar /* initializer note */ = new Jar();
        jar.Seal();
    }
}

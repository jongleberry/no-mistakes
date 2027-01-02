using System.Collections.Generic;
using Review.Core;

namespace Review.Use;

public class CommentedDeclarators
{
    public void Run(List<Jar> jars)
    {
        var jar /* initializer note */ = new Jar();
        jar.Seal();
        foreach (var item /* foreach note */ in jars)
        {
            item.Seal();
        }
    }
}

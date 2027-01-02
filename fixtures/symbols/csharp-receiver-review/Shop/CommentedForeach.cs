using System.Collections.Generic;
using Review.Core;

namespace Review.Use;

public class CommentedForeach
{
    public void Run(List<Jar> jars)
    {
        foreach (var item /* foreach note */ in jars)
        {
            item.Seal();
        }
    }
}

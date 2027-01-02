using System;
using System.Linq;

namespace Shop;

public class GroupJoin
{
    private readonly Jar j = new();

    public object Read(Exception[] errors) =>
        from e in errors
        join Exception j in errors on e equals j into matches
        select j.Message;
}

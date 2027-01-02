using System;
using System.Linq;

namespace Shop;

public class AfterInto
{
    private readonly Jar j = new();

    public object Read(Exception[] errors) =>
        from Exception j in errors select j into error select j.Message;
}

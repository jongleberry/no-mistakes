using System;
using System.Linq;

namespace Shop;

public class AfterQuery
{
    private readonly Jar j = new();

    public string Read(Exception[] errors)
    {
        _ = from Exception j in errors select j;
        return j.Message;
    }
}

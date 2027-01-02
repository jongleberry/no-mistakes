using System;

namespace Shop;

public class AfterCatch
{
    private readonly Jar ex = new();

    public string Read()
    {
        try { return System.Environment.CurrentDirectory; }
        catch (Exception ex) { System.Console.WriteLine(ex); }
        return ex.Message;
    }
}

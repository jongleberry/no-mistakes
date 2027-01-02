using System;

namespace Shop;

public class FrameworkCatch
{
    public string Read()
    {
        try { return System.Environment.CurrentDirectory; }
        catch (Exception ex) when (ex.Message.Length > 0) { return ex.Message; }
    }
}

namespace ShadowLocal;

public class LocalCaller
{
    public string Run()
    {
        var System = new LocalTarget();
        return System.Combine("a", "b");
    }
}

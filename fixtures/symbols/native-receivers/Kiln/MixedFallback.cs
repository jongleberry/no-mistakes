namespace Pottery;

public class MixedFallback
{
    public int Run()
    {
        var item = (new Goblet() as Goblet) ?? new Vessel();
        return item.Coat(1);
    }
}

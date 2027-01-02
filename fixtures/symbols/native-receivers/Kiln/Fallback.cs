namespace Pottery;

public class Fallback
{
    public int Run(Vessel prior)
    {
        var item = prior ?? new Vessel();
        return item.Coat(1);
    }
}

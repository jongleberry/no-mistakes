namespace Pottery;

public class Mixed
{
    public int Run(bool first)
    {
        var item = first ? new Goblet() : new Vessel();
        return item.Coat(1);
    }
}

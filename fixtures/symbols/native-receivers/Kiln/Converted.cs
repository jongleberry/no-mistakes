namespace Pottery;

public class Converted
{
    public int Run()
    {
        var item = new Goblet() as Vessel;
        return item.Coat(1);
    }
}

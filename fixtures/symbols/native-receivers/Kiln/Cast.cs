namespace Pottery;

public class Cast
{
    public int Run()
    {
        var item = (Vessel)new Goblet();
        return item.Coat(1);
    }
}

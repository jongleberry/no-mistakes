namespace Pottery;

public class WrappedFactory
{
    private static Goblet Make(Vessel input) => new Goblet();

    public int Run()
    {
        var item = (Make(new Vessel()))!;
        return item.Coat(1);
    }
}

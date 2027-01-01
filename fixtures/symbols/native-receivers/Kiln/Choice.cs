namespace Pottery;

public class Choice
{
    public int Run(bool first)
    {
        var item = first ? new Vessel() : new Vessel();
        return item.Coat(1);
    }
}

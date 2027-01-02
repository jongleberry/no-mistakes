namespace Pottery;

public class MixedParameter
{
    public int Run(bool first, Goblet other)
    {
        var item = first ? other : new Vessel();
        return item.Coat(1);
    }
}

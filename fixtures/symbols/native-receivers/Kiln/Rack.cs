namespace Pottery;

public class Rack
{
    public bool Ready()
    {
        var tile = Mould.Cast();
        return tile.Dry;
    }
}

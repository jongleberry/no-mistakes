namespace Pottery;

public class Tray
{
    public void Mark(IClay material) => material.Stamp<string>("leaf");

    private IClay Pour() => throw new System.NotImplementedException();

    public bool Check()
    {
        var sample = Pour();
        return sample.Dry;
    }
}

public static class Mould
{
    public static IClay Cast() => throw new System.NotImplementedException();
}

namespace Enamel;

public partial class Wheel
{
    public void Finish() => clay.Stamp<int>(7);
    private readonly Glaze clay = new();
}

public class Glaze
{
    public void Stamp<T>(T pattern) { }
}

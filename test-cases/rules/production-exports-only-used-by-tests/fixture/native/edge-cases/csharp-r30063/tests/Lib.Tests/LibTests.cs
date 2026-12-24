namespace Lib.Tests;

public class LibTests
{
    public void Check()
    {
        _ = new Hidden();
        _ = new Widget();
        _ = new Cache();
        _ = new Gated();
        _ = Shapes.Sphere.Create();
        _ = new Item();
        _ = new Failure();
        _ = new Factor();
        _ = new Label();
        _ = new Index();
        _ = new Tint();
        _ = new Kept();
        _ = new Dropped();
        _ = new Box<int>();
    }
}

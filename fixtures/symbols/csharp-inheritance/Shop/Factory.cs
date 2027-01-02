namespace Shop;

public class Factory
{
    private BigJar Make() => new();
    public void Use() { var jar = Make(); jar.Inspect(); }
}

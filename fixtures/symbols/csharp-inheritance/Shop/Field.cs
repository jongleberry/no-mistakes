namespace Shop;

public class Field
{
    private readonly BigJar _jar = new();
    public void Use() => _jar?.Seal();
}

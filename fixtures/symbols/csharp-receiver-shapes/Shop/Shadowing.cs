using Shop.Core;

namespace Shop.Use;

public class Shadowing
{
    private Jar jar = new();

    public void Run()
    {
        Shop.Foreign.Jar jar = new();
        jar.Seal();
    }
}

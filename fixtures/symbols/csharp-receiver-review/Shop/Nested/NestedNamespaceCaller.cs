using Outer.Inner;

namespace Review.Use;

public class NestedNamespaceCaller
{
    public void Run()
    {
        var jar = new Jar();
        jar.NestSeal();
    }
}

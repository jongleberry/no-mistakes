using Review.Core;

namespace Review.Use;

public class GenericFactoryCaller
{
    public void Run()
    {
        var jar = GenericFactory.Create<Jar>(new ExternalOptions());
        jar.Seal();
    }
}

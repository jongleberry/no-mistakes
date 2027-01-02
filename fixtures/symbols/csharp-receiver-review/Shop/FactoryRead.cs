using Review.Core;

namespace Review.Use;

public class FactoryRead
{
    public string Read(dynamic repo)
    {
        var jar = repo.Load();
        return jar.Label;
    }
}

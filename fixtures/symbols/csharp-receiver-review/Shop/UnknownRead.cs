using Review.Core;

namespace Review.Use;

public class UnknownRead
{
    public string Read(dynamic repo) => repo.Load().Label;
}

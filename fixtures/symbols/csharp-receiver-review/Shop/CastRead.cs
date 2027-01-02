using Review.Core;

namespace Review.Use;

public class CastRead
{
    public string Read(object item) => ((Jar)item).Label;
}

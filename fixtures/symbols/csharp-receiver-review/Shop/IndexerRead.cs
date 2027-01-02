using Review.Core;

namespace Review.Use;

public class IndexerRead
{
    public string Read(Jar[] jars) => jars[0].Label;
}

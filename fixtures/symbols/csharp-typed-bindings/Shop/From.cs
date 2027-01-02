using System.Linq;

namespace Shop;

public class From
{
    public object Read(Jar[] jars) =>
        from Jar j in jars select j.Message;
}

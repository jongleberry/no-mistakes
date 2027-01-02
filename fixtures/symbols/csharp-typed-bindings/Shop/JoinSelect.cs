using System.Linq;

namespace Shop;

public class JoinSelect
{
    public object Read(Jar[] jars) =>
        from item in jars
        join Jar j in jars on item equals j
        select j.Message;
}

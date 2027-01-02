using System.Linq;

namespace Shop;

public class Join
{
    public object Read(string[] labels, Jar[] jars) =>
        from label in labels
        join Jar /* range */ j in jars on label equals j.Message
        select label;
}

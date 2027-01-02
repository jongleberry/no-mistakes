using Review.Core;

namespace Review.Use;

public class ArrayReceivers
{
    public void Run(Jar[] jars, ArrayBox box)
    {
        jars.Clone();
        box.Items.Clone();
        jars.ToString();
        box.Items.ToString();
    }
}

public class ArrayBox
{
    public Jar[] Items { get; } = System.Array.Empty<Jar>();
}

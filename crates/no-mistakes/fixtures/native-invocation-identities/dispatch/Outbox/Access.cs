using System;

namespace Outbox;

public static class Meter
{
    private static void Record(int number) {}
    public static void Record(long number) {}

    public static void Inside() { Record(1); }
}

public class Counter
{
    public void Run(int number, bool flag, string label)
    {
        Meter.Record(1);
        number.ToString();
        flag.ToString();
        label.Trim();
    }
}

public class Conversions
{
    public void Render(byte a, sbyte b, short c, ushort d, uint e, long f, ulong g,
        char h, float i, double j, decimal k, object item, nint offset, nuint size)
    {
        a.ToString();
        b.ToString();
        c.ToString();
        d.ToString();
        e.ToString();
        f.ToString();
        g.ToString();
        h.ToString();
        i.ToString();
        j.ToString();
        k.ToString();
        item.ToString();
        offset.ToString();
        size.ToString();
    }
}

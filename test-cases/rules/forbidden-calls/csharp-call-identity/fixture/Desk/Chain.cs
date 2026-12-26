using Ledger;
namespace Desk;

public class Chain : Stamp
{
    public Chain() : this(1) {}
    public Chain(int id) : base(id) {}

    public void Route()
    {
#if false
        Stamp.Mark(1);
#elif true
        Stamp.Mark(2);
#else
        Stamp.Mark(3);
#endif
#if CUSTOM_BUILD
        Stamp.Mark(4);
#endif
    }
}

public class Allowed { public void Mark() {} }
public class Restricted { public void Mark() {} }

public class Switchboard
{
    public void Print(Allowed first, Restricted second)
    {
#if CUSTOM_BUILD
        Allowed value = first;
#else
        Restricted value = second;
#endif
        value.Mark();
        second.Mark();
    }
}

using Parcel;

namespace Outbox;

public interface IHash { int GetHashCode(); }

public class Ticket : IHash
{
    public int Read() => base.GetHashCode();
}

public class Bin
{
    public static void Put(int value) {}
}

public class Bin<T>
{
    public static void Put(long value) {}
}

public class Warehouse : Freight
{
    public void Run()
    {
        base.Load(1);
        base.Unload(1);
        Bin.Put(1);
        Bin<string>.Put(1);
    }
}

public interface IReceipt
{
    private static void Print(int value) {}
    public static void Print(long value) {}
}

public class Batch
{
    static Batch() {}
    public Batch(int size = 0) {}

    public static Batch Build(System.Random random)
    {
        IReceipt.Print(1);
        random.Next();
        return new();
    }
}

public interface ITrace { void Record(int id); }

public class Trace : ITrace
{
    void ITrace.Record(int id) {}
    public void Record(long id) {}
    public Trace Make() => this;
    public void Run()
    {
        Record(1);
        Badge.Draw(1);
        Make().Run();
    }
}

file class Badge { public static void Draw(long id) {} }

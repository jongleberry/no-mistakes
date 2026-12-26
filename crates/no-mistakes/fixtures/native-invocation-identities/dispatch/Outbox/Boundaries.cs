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
    public static void Print() {}
}

public class Batch
{
    static Batch() {}
    public Batch(int size = 0) {}

    public static Batch Build(System.Random random)
    {
        IReceipt.Print();
        random.Next();
        return new();
    }
}

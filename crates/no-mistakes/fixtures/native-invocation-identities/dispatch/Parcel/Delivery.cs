namespace Parcel;

public interface IRoute { void Send(string address); }

public class Mailer : IRoute
{
    public Mailer(string address) {}
    public Mailer(int id) {}
    public int Tag { get; set; }
    public void Send(string address) {}
    public void Send(int id) {}
}

public class Queue { public void Send(string address) {} }

public class Route
{
    public virtual void Send(string address) {}
}

public static class Tools
{
    public static void Dispatch(string address) {}
    public static void Dispatch(int id) {}
    public static void Dispatch(bool flag) {}
    public static void Dispatch(char key) {}
}

public class Freight
{
    private protected void Load(int value) {}
    public void Load(long value) {}
    protected internal void Unload(int value) {}
}

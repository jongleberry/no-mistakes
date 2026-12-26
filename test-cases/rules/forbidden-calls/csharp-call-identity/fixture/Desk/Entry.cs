using Ledger;

namespace Desk;

public interface IPrinter { void Mark(int id); }
public class Entry
{
    public void Run()
    {
        Stamp.Mark(1);
        Stamp.Forward();
        Stamp.Mark("copy");
        Mark(1);
    }

    public void Print(IPrinter printer) => printer.Mark(4);
    public Stamp Create() => new(5);
    public void Clean() => Mark(6);
    private void Mark(int id) {}
}

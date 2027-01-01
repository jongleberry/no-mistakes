namespace Shop;

public class NullArms
{
    public void Run(bool flag)
    {
        var choice = flag ? new Glaze() : null;
        if (choice != null) choice.ConditionalNull();
        var fallback = new Glaze() ?? null;
        fallback.CoalescedNull();
        var match = flag switch { true => new Glaze(), _ => null };
        if (match != null) match.SwitchNull();
    }
}

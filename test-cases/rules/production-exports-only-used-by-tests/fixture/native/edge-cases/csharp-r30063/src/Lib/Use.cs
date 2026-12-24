namespace Lib;

public class Use
{
    public Tint Tint { get; set; }

    public int Run()
    {
        int Widget = 1;
        return Widget + 1;
    }

    public object Make() => new Cache<int>();

    public System.Type Unbound() => typeof(Lib.Box<>);

    public void Binders(object data)
    {
        foreach (var Item in new[] { 1 }) { _ = Item; }
        try { } catch (System.Exception Failure) { _ = Failure; }
        System.Func<int, int> f = Factor => Factor + 1;
        if (data is string Label) { _ = Label; }
        for (int Index = 0; Index < 1; Index++) { _ = Index; }
    }

#if false
    public object Skipped() => new Gated();
#else
    public object Active() => new Kept();
#endif

#if true
    public int Always => 1;
#else
    public object Inactive() => new Dropped();
#endif

#if !DEBUG && TRACE
    public int Unknown => 2;
#endif
}

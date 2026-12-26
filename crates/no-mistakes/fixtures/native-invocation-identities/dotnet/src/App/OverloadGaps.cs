namespace Demo.App;

public class Stamp
{
    public Stamp(int id) { Mark(); var missing = ; }
    public Stamp(string label) { Mark(); }
    public void Apply(int id) { Mark(); var missing = ; }
    public void Apply(string label) { Mark(); }
    private void Mark() {}
}

public class Unrelated
{
    private int broken = ;
}

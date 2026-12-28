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

public class Api
{
    public Api(int id) { Broken( ; Mark(); }
    public Api(string label) { Mark(); }

    public void Map<T>(T value) { Mark(); var missing = ; }
    public void Map<T, U>(T first, U second) { Mark(); }

    public void Update(int value) { Mark(); }
    public void Update(ref int value) { Mark(); var missing = ; }

    private void Mark() {}
}

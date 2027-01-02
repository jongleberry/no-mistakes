namespace Harbor;

public class CoverageTarget
{
    public void GlobalCall() { }
    public void AliasCall() { }
    internal void InternalCall() { }
    public int Tag { get; set; }
}

public class Box<T>
{
    public class Item
    {
        public void Ping() { }
    }
}

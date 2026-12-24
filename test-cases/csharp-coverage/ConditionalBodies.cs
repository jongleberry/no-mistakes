public class C {
    public C(int x)
        : base(x)
    #if DEBUG
        { }
    #endif
    public int Get()
    #if DEBUG
        { return 1; }
    #else
        => 2;
    #endif
    public int P {
        set
        #if DEBUG
            { _ = value; }
        #else
            => _ = value;
        #endif
    }
}

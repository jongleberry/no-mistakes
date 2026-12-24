public class A {
    #if DEBUG
    [Obsolete("conditional")]
    #endif
    public void M(
        [System.Runtime.InteropServices.In]
        int value) {}
}

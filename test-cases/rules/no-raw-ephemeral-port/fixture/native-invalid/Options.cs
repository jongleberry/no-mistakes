#if DEBUG
public sealed class Options
#else
public class Options
#endif
{
    public void Setup(
#if DEBUG
        int level,
#endif
        string name) { }

    public void Start() => Setup(
#if DEBUG
        1,
#endif
        "sample");
}

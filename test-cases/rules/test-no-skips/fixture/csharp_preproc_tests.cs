using Xunit;

public class PreprocessorTests
{
    [Fact(Skip = "later")]
    public void SkippedOutsideConditional() {}

    public int Limit()
#if DEBUG
    { return 1; }
#else
    => 2;
#endif
}

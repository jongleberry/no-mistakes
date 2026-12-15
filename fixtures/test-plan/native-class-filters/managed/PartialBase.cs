using NUnit.Framework;
public abstract class SharedChecks {
    [Test] public void Runs() {}
}
public partial class SplitChecks : SharedChecks {}

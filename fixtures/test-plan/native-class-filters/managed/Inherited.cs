using Xunit;
public abstract class BaseChecks {
    [Fact] public void Runs() {}
}
public class DerivedChecks : BaseChecks {}

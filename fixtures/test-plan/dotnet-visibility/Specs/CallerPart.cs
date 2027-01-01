namespace Example {
    public partial class Container {
        [Xunit.Fact] public void CallsHelper() {
            _ = Helper.Calculate() + Helper.Current + Helper.Limit;
        }
    }
}

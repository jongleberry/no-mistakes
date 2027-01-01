public class UsesNames {
    [Xunit.Fact] public void Read() {
        _ = new Item();
        _ = new Earlier();
        _ = new Product();
        _ = Catalog.Value + Catalog.Fetch() + Before.EarlierValue;
    }
}

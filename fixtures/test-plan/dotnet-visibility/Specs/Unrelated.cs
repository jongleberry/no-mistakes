namespace Example;
public class Unrelated {
    [Xunit.Fact] public void UsesDifferentHelper() {
        _ = Helper.Calculate() + Helper.Current + Helper.Limit;
    }
}
internal class Helper {
    public static int Calculate() => Limit;
    public static int Current => Limit;
    public const int Limit = 5;
}

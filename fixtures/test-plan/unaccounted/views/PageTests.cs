namespace Views;
public class PageTests {
    public string ReadPage() => System.IO.File.ReadAllText("src/Page.xaml");
}

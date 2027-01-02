using System.IO;
using System.Xml;
using Xunit;

public class DocumentTests
{
    [Fact]
    public void Check()
    {
        var doc = new XmlDocument();
        doc.Load("Views/" + "Xml.xaml");
        new System.Xml.XmlDocument().Load("Views/Qualified.xaml");
        XmlDocument implicitDoc = new();
        implicitDoc.Load(filename: "Views/Implicit.xaml");
        LoadPage("Views/Instance.xaml");
        var unrelated = new Widget();
        unrelated.Load("Views/Other.xaml");
        File.ReadAllText("Views/" ?? "Other.xaml");
    }

    private void LoadPage(string page)
    {
        var document = new System.Xml.XmlDocument();
        document.Load(page);
    }

    private class Widget { public void Load(string name) { } }
}

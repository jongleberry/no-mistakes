using System.Resources;

namespace Labels;

public static class Text {
    public static string? Greeting =>
        new ResourceManager("Labels.Strings", typeof(Text).Assembly).GetString("Greeting");
}

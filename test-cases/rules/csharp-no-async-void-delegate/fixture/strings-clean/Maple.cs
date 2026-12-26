class Maple
{
    void Bind(string name)
    {
        var note = "new Command(async () => Fake())";
        var show = new Command(() => _ = DisplayAlert("Title", "Message", "OK"));
        var path = @"C:\fern\leaf";
        MainThread.BeginInvokeOnMainThread(() => _ = Save(@"one ""two"""));
        var example = """new Command(async () => Fake())""";
        var raw = new Command(() => _ = Save("""say "hello" """));
        var label = $"Welcome {name}";
        MainThread.BeginInvokeOnMainThread(() => _ = Save($"Hello {name}"));
        var text = $"{new Command(() => _ = Save("yes"))}";
    }
}

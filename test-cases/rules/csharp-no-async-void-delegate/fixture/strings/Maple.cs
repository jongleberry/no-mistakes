class Maple
{
    void Bind(string name)
    {
        var note = "new Command(async () => Fake())";
        var show = new Command(async () => await DisplayAlert("Title", "Message", "OK"));
        var path = @"C:\fern\leaf";
        MainThread.BeginInvokeOnMainThread(async () => await Save(@"one ""two"""));
        var example = """new Command(async () => Fake())""";
        var raw = new Command(async () => await Save("""say "hello" """));
        var label = $"Welcome {name}";
        MainThread.BeginInvokeOnMainThread(async () => await Save($"Hello {name}"));
        var text = $"{new Command(async () => await Save("yes"))}";
    }
}

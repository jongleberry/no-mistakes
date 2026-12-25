class Toolbar
{
    void Build()
    {
        // no-mistakes-disable-next-line csharp-no-async-void-delegate: errors are handled inside
        var save = new Command(
            async () => await SaveAsync());
    }
}

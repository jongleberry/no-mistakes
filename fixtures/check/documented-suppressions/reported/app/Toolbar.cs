class Toolbar
{
    void Build()
    {
        var save = new Command(
            async () => await SaveAsync());
        var open = new Command(async () => await OpenAsync());
    }
}

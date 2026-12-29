class Instance
{
    int Run(Local x)
    {
        var y = new Local();
        return x.Twice() + new Local().Twice() + y.Twice();
    }
}

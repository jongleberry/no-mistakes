namespace App;

public class Caller
{
    public string Run(GreetingFormatter formatter)
    {
        var greeter = new Greeter();
        var ignored = "UnusedMethod";
        var ignoredRaw = """
        UnusedMethod
        """;
        var prefix = Greeter.DefaultGreeting + greeter.GreetingPrefix;
        var count = greeter.Items.Count;
        var pairTask = greeter.FetchPairAsync();
        return formatter(greeter.FormatGreeting(prefix + count + pairTask + ignored + ignoredRaw));
    }
}

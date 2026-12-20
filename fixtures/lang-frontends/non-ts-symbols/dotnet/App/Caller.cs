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
        return formatter(greeter.FormatGreeting(prefix + ignored + ignoredRaw));
    }
}

namespace App;

public struct GreetingBadge {}

public interface IGreetingService {}

public enum GreetingMode
{
    Formal
}

public delegate string GreetingFormatter(string name);

public class Greeter
{
    public const string DefaultGreeting = "Hello";
    public string GreetingPrefix { get; set; } = "Hi";

    public string FormatGreeting(string name) => name;

    public string UnusedMethod() => "";

    private void PrivateHelper() {}
}

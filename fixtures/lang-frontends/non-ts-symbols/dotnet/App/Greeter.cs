using System.Collections.Generic;
using System.Threading.Tasks;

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
    public Dictionary<string, int> Items { get; } = new();

    public string FormatGreeting(string name) => name;

    public Task<(int, string)> FetchPairAsync() => Task.FromResult((1, DefaultGreeting));

    public string UnusedMethod() => "";

    private void PrivateHelper() {}
}

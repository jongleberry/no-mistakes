using System;

namespace Shop;

public class Stored
{
    private readonly string label = "jar";
    private string Text { get; } = @"jar";
    private int? Count { get; } = 2;
    private readonly Type kind = typeof(int);
    private readonly string[] labels = ["jar"];

    public void Read(int? number, string? text, int[] numbers)
    {
        _ = label.Trim();
        _ = this.Text.Trim();
        _ = this.Count.GetValueOrDefault();
        _ = kind.Name;
        _ = labels[0].Trim();
        _ = number.GetValueOrDefault();
        _ = text?.Trim();
        _ = numbers.Clone();
        _ = new int[1].Length;
        _ = ((string[])labels).Length;
        _ = ((int?)1).GetValueOrDefault();
        var array = new string[1];
        _ = array.Length;
        var inferred = new[] { "one", "two" };
        _ = inferred.Length;
        _ = inferred[0].Trim();
    }
}

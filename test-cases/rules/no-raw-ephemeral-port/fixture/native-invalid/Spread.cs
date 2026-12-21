class Spread
{
    string[] Merge(string[] rest) { return [new Item().Name, .. rest]; }
    class Item { public string Name => "sample"; }
}

using System.Threading.Tasks;

namespace Shop;

public partial class Glaze
{
    private T Make<T>(T input) => input;

    public async Task Apply()
    {
        var polished = new Brush().Configure().Configure();
        polished.Polish();
        var plain = Make<Glaze>(new Glaze());
        plain.Plain();
        var instance = this.Make<Glaze>(new Glaze());
        instance.Instance();
        var external = Maker.Echo<Glaze>(new Glaze());
        external.Static();
        var delayed = await Batch.Start();
        delayed.Delayed();
        var deferred = await Batch.Next();
        deferred.Deferred();
    }
}

public static class Batch
{
    public static Task<Glaze> Start() => Task.FromResult(new Glaze());
    public static ValueTask<Glaze> Next() => new(new Glaze());
}

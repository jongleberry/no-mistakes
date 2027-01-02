using System.Threading.Tasks;

namespace Shop;

public class NullableTasks
{
    private static Task<Vessel>? FetchTask() => Task.FromResult(new Vessel());
    private static ValueTask<Vessel>? FetchValueTask() => new ValueTask<Vessel>(new Vessel());

    public async Task Run(
        Task<Vessel>? pendingTask,
        ValueTask<Vessel>? pendingValue,
        System.Threading.Tasks.Task<Vessel>? qualifiedTask)
    {
        var fromTask = await pendingTask!;
        fromTask.NullableTask();

        var fromValue = await pendingValue!;
        fromValue.NullableValueTask();

        var fromQualified = await qualifiedTask!;
        fromQualified.NullableQualifiedTask();

        var fromFactory = await FetchTask()!;
        fromFactory.NullableFactoryTask();

        var fromValueFactory = await FetchValueTask()!;
        fromValueFactory.NullableValueFactoryTask();
    }
}

using System.Threading;
using System.Threading.Tasks;

class Context
{
    async Task Start(Task partial)
    {
        await partial.WaitAsync(CancellationToken.None);
    }

    void Reset(string[] partial)
    {
        partial[0]!.Trim().ToString();
    }
}

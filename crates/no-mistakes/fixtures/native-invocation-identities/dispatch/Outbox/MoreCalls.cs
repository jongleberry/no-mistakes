using System.Threading.Tasks;
using Parcel;

namespace Outbox;

public class MoreCalls
{
    private void Pick(int value) {}
    private void Pick(int? value) {}
    private void Write(ref int value) {}
    private void Write(long value) {}

    public void Run(int? value, int number, System.Reflection.MethodInfo method)
    {
        Pick(value);
        Pick(number);
        Write(1);
        Write(ref number);
        method.Invoke(null, null);
    }

    public async Task<Mailer> Build()
    {
        await Task.Yield();
        return new(1);
    }

    public async System.Threading.Tasks.Task<Mailer> Create() =>
        new("box") { Tag = await Task.FromResult(1) };
}

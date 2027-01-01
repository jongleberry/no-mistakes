using System.Threading.Tasks;

namespace Workshop;

public partial class Shared
{
    private readonly Shared tool;
    public Shared() { tool = this; }
    private Shared Make() => this;
    private Task<Shared> Fetch() => Task.FromResult(this);
    public static Task<Shared> CreateAsync() => Task.FromResult(new Shared());

    public void Branch() {}
    private void Hidden() {}
    public void Wrapped() {}
    public void Field() {}
    public void Sibling() {}
    public void Qualified() {}
    public void Configured() {}
    public void Instance() {}
    public void Pending() {}
    public void Completed() {}
    public void Parameter() {}
}

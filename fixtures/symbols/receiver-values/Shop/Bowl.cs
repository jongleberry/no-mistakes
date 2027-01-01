namespace Shop;

public record Bowl
{
    public int Size { get; init; }
    public Bowl Configure() => this;
    public Bowl Value => this;
    public Bowl this[int index] => this;
    public static Bowl operator +(Bowl left, Bowl right) => left;
    public static Bowl operator -(Bowl bowl) => bowl;

    public void Choose() { }
    public void Copy() { }
    public void Assign() { }
    public void Check() { }
    public void Uncheck() { }
    public void Fluent() { }
    public void Optional() { }
    public void Index() { }
    public void Property() { }
    public void Operator() { }
    public void Unary() { }
    public void Array() { }
    public void Tuple() { }
    public void Anonymous() { }
    public void Lambda() { }
    public void Query() { }
    public void Unknown() { }
    public void Qualified() { }
    public void Nullable() { }
    public void CoalesceAssign() { }
    public void Conditional() { }
    public void Fallback() { }
    public void Local() { }
    public void Typed() { }
    public void Select() { }
    public void Instance() { }
    public System.Runtime.CompilerServices.TaskAwaiter<Bowl> GetAwaiter() =>
        System.Threading.Tasks.Task.FromResult(this).GetAwaiter();
    public void Generic() { }
    public void Pattern() { }
    public void Awaited() { }
    public void DefaultValue() { }
    public void Compound() { }
    public void Same() { }
    public void OtherResult() { }
    public void Scoped() { }
}

namespace Harbor;

public partial class Worker
{
    public void Run()
    {
        _service.Dispatch();
        this._service.Dispatch();
        _secondary?.Flush();
        _conditional.ConditionalCall();
        _baseRef.UnresolvedField();
        _inner.Ping();
    }
}

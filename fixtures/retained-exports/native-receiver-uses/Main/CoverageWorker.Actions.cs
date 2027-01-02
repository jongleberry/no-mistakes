namespace Harbor;

public partial class CoverageWorker
{
    public void Run()
    {
        _globalTarget.GlobalCall();
        _aliasTarget.AliasCall();
        _internalTarget.InternalCall();
        _nestedGeneric.Ping();
        var tag = _nullableTarget?.Tag;
        _ = tag;
    }

    public void ShadowMore(CoverageTarget[] items)
    {
        foreach (var _internalTarget in items)
        {
            _internalTarget.InternalCall();
        }
    }
}

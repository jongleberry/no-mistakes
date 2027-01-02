using ServiceAlias = Harbor.CoverageTarget;

namespace Harbor;

public partial class CoverageWorker
{
    private readonly global::Harbor.CoverageTarget _globalTarget;
    private readonly ServiceAlias _aliasTarget;
    private readonly CoverageTarget _internalTarget;
    private readonly global::Harbor.Box<int>.Item _nestedGeneric;
    private readonly CoverageTarget? _nullableTarget;
}

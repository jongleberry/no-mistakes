namespace Harbor;

public partial class Worker : ExternalWorkerBase
{
    private readonly Service _service;
    private readonly Service _secondary;
#if ALT
    private readonly UnrelatedTarget _conditional;
#else
    private readonly Service _conditional;
#endif
    private readonly ExternalServiceBase _baseRef;
    private readonly PlainService _plain;
    private readonly Outer.Inner _inner;
}

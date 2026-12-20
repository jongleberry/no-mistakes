// no-mistakes-disable-file forbidden-lint-suppressions -- reviewed exception
using System.Diagnostics.CodeAnalysis;

namespace SampleApp;

public class FileSuppressed
{
#pragma warning disable CA1001
    [SuppressMessage("Design", "CA1001")]
    public void Run() {}
}

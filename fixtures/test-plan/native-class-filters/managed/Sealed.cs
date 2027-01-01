using System;
using Xunit;

public sealed partial class ParcelChecks {
    [Fact] public void Arrives() {}

    private sealed class Receipt : IDisposable {
        public void Dispose() {}
    }
}

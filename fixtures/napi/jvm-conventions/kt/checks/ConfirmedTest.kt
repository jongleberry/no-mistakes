package checks
import kotlin.test.Test
import ops.CompareMarker
import ops.ComponentMarker
import ops.HasNextMarker
import ops.IndexMarker
import ops.StoreMarker
import ops.IteratorMarker
import ops.NextMarker
import ops.OrdinaryMarker
import ops.ProvideMarker
import ops.ReadMarker
import ops.SkippedMarker
import ops.TextMarker
import ops.WriteMarker
class ConfirmedTest {
    @Test fun verify() {
        check(listOf(
            CompareMarker(),
            ComponentMarker(),
            HasNextMarker(),
            IndexMarker(),
            StoreMarker(),
            IteratorMarker(),
            NextMarker(),
            OrdinaryMarker(),
            ProvideMarker(),
            ReadMarker(),
            SkippedMarker(),
            TextMarker(),
            WriteMarker(),
        ).isNotEmpty())
    }
}

package ops
import kotlin.reflect.KProperty
class WriteMarker
operator fun Delegate.setValue(owner: Any?, property: KProperty<*>, value: Int) { n = value }

package ops
import kotlin.reflect.KProperty
class ReadMarker
operator fun Delegate.getValue(owner: Any?, property: KProperty<*>) = n

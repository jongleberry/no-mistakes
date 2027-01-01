package ops
import kotlin.reflect.KProperty
class ProvideMarker
operator fun Value.provideDelegate(owner: Any?, property: KProperty<*>) = Delegate(n)

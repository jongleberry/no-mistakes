package ops
import org.junit.runners.Suite
class LocalRunner(type: Class<*>) : Suite(type, emptyArray<Class<*>>())

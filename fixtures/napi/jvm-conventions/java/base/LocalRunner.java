package base;
import org.junit.runners.Suite;
import org.junit.runners.model.InitializationError;
public class LocalRunner extends Suite {
    public LocalRunner(Class<?> type) throws InitializationError {
        super(type, new Class<?>[0]);
    }
}

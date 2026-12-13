namespace Demo;

public class Service {
    public int Prelude() {
        return 1;
    }

    public string? First(bool flag) {
        if (flag) {
            return null;
        }
        return "first";
    }

    public string? Second(bool flag) {
        if (flag) {
            return null;
        }
        return "second";
    }
}

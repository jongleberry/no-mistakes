interface Contract { int Skip(); }
interface OperatorContract { static abstract int operator +(int left, int right); }
class Branch {
    Branch(bool flag) { if (flag) return; }
    int Pick(string value) {
        System.Func<int, int> map = n => n > 0 ? n : 0;
        return (value?.Length ?? 0) switch { 1 => map(1), _ => 0 };
    }
    string Plain() => "if && ??";
    public static Branch operator +(Branch left, Branch right) {
        if (left != null && right != null) return left;
        return right;
    }
    public static explicit operator int(Branch value) {
        if (value != null && value.Pick("") > 0) return 1;
        return 0;
    }
    ~Branch() {
        if (System.Environment.HasShutdownStarted && System.AppDomain.CurrentDomain.IsFinalizingForUnload()) return;
    }
    public static Branch operator -(Branch value) => value;
}

interface Contract { int Skip(); }
class Branch {
    Branch(bool flag) { if (flag) return; }
    int Pick(string value) {
        System.Func<int, int> map = n => n > 0 ? n : 0;
        return (value?.Length ?? 0) switch { 1 => map(1), _ => 0 };
    }
    string Plain() => "if && ??";
}

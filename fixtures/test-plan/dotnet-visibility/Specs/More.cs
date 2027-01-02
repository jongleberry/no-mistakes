public partial class Outer {
    partial class Inner {
        public const int Limit = 2;
        public static int ReadLimit() => Limit;
    }
}

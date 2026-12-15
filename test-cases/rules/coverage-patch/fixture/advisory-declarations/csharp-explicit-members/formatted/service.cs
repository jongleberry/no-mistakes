interface IStore<T, U> { int this[int index] { get; } }
interface IAdd<T, U> { static abstract T operator +(T left, T right); }
struct Store : IStore<int, string>, IAdd<Store, int> {
    int IStore<int, string>.this[int index] {
        get {
            return index;
        }
    }
    static Store IAdd<Store, int>.operator +(Store left, Store right) {
        return left;
    }
}

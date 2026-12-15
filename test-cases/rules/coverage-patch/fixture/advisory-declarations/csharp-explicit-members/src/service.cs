interface IFirst { int this[int index] { get; } }
interface ISecond { int this[int index] { get; } }
class Store : IFirst, ISecond {
    int IFirst.this[int index] {
        get {
            return index;
        }
    }
    int ISecond.this[int index] {
        get {
            return index;
        }
    }
}
interface IAddFirst<T> where T : IAddFirst<T> { static abstract T operator +(T left, T right); }
interface IAddSecond<T> where T : IAddSecond<T> { static abstract T operator +(T left, T right); }
interface IConvertFirst<T> where T : IConvertFirst<T> { static abstract explicit operator int(T value); }
interface IConvertSecond<T> where T : IConvertSecond<T> { static abstract explicit operator int(T value); }
struct Boxed : IAddFirst<Boxed>, IAddSecond<Boxed>, IConvertFirst<Boxed>, IConvertSecond<Boxed> {
    static Boxed IAddFirst<Boxed>.operator +(Boxed left, Boxed right) {
        return left;
    }
    static Boxed IAddSecond<Boxed>.operator +(Boxed left, Boxed right) {
        return left;
    }
    static explicit IConvertFirst<Boxed>.operator int(Boxed value) {
        return 1;
    }
    static explicit IConvertSecond<Boxed>.operator int(Boxed value) {
        return 1;
    }
}

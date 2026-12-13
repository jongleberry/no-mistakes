using System;
class Reader {
    void Parse<T>() {
        Console.WriteLine("parse");
    }
    void Parse<T, U>() {
        Console.WriteLine("parse");
    }
    public event Action First {
        add {
            Console.WriteLine("add");
        }
        remove {
            Console.WriteLine("remove");
        }
    }
    public event Action Second {
        add {
            Console.WriteLine("add");
        }
        remove {
            Console.WriteLine("remove");
        }
    }
}
interface IFirst { event Action Changed; }
interface ISecond { event Action Changed; }
class Signals : IFirst, ISecond {
    event Action IFirst.Changed {
        add {
            Console.WriteLine("listen");
        }
        remove { }
    }
    event Action ISecond.Changed {
        add {
            Console.WriteLine("listen");
        }
        remove { }
    }
}
class Bucket<T> {
    public int Size() {
        return 4;
    }
}
class Bucket<T, U> {
    public int Size() {
        return 4;
    }
}

using System;
using Npgsql;

class BaseRow(int count) {}

class Row(int seed) : BaseRow(new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()) {
    int field = new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
    Func<int> load = () => new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
    int Initial { get; } = new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
    int Value => new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
    int Total {
        get { return new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery(); }
        set { _ = new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery(); }
    }
    int this[int key] {
        get => new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
        set => _ = new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
    }
    int this[string key] => new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
    public event Action Updated {
        add { _ = new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery(); }
        remove { _ = new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery(); }
    }
    public static int operator +(Row a, Row b) => new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
    public static explicit operator int(Row value) => new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
    ~Row() { _ = new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery(); }
    static Row() { _ = new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery(); }
    int Load() => new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
    int Read() {
        return Local();
        int Local() => new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
    }
}

// Syntax-only recovery case. An invocation is not a constant C# default.
class Defaults {
    int Read(int count = new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()
        + new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery()) => count;
}

class Stopped {
    void Read() {
        return;
        new NpgsqlCommand("SELECT 1 OFFSET 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
        new NpgsqlCommand("SELECT 1", new NpgsqlConnection("Host=sample")).ExecuteNonQuery();
    }
}

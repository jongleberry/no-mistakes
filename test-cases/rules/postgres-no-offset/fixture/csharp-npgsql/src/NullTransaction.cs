using Npgsql;

class NullTransaction {
    void Run(NpgsqlConnection conn) {
        using var cmd = new NpgsqlCommand("SELECT id FROM accounts LIMIT 1 OFFSET 1", conn, transaction: null);
        cmd.ExecuteReader();
    }
}

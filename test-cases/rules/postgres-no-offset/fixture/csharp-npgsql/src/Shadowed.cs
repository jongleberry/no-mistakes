using Npgsql;

namespace ShadowedApp;

public sealed class NpgsqlConnection
{
    public NpgsqlConnection(string cs) {}
}

public sealed class NpgsqlCommand
{
    public NpgsqlCommand(string sql, NpgsqlConnection conn) {}
    public void ExecuteReader() {}
}

public sealed class ShadowedRepo
{
    public void Run(string cs)
    {
        var conn = new NpgsqlConnection(cs);
        var cmd = new NpgsqlCommand("SELECT id FROM accounts LIMIT 10 OFFSET 10", conn);
        cmd.ExecuteReader();
    }
}

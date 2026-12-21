using Npgsql;

class Repo {
    void Run(NpgsqlConnection conn, NpgsqlTransaction tx) {
        using var named = new NpgsqlCommand(cmdText: "SELECT 1 OFFSET 1", conn, tx);
        named.ExecuteScalar();

        using var cmd = new NpgsqlCommand("SELECT 2 OFFSET 2", conn);
        var alias = cmd;
        alias.CommandText = "SELECT 3";
        cmd.ExecuteReader();
    }
}

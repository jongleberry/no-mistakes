using Npgsql;

class Repo {
    void Run(NpgsqlConnection conn, bool active) {
        using var cmd = new NpgsqlCommand("SELECT 1 OFFSET 10", conn);
        while (active) {
            cmd.CommandTimeout = 5;
            cmd.Parameters.Clear();
            cmd.ExecuteReader();
        }
        try {
            cmd.CommandTimeout = 10;
            cmd.ExecuteScalar();
        } finally {}
        var alias = cmd;
        string suffix = " LIMIT ";
        suffix += "5";
        alias = cmd;
        cmd.CommandText = "SELECT 2 OFFSET 10";
        alias.CommandText += " LIMIT 5";
        cmd.ExecuteReader();
    }
}

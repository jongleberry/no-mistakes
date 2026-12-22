using Npgsql;

class Bindings {
    void Run(NpgsqlConnection conn, bool flag) {
        var cmd = new NpgsqlCommand("SELECT 1", conn);
        var text = flag ? (cmd.CommandText = "SELECT 1 OFFSET 10") : (cmd.CommandText = "SELECT 2");
        cmd.ExecuteReader();
        text = flag ? (cmd.CommandText = "SELECT 3") : (cmd.CommandText = "SELECT 4");
        cmd.ExecuteReader();

        var stable = new NpgsqlCommand("SELECT 5", conn);
        while (flag) {
            var alias = cmd;
            alias.CommandText = "SELECT 6 OFFSET 1";
            break;
        }
        cmd.ExecuteReader();
        stable.ExecuteReader();
    }
}

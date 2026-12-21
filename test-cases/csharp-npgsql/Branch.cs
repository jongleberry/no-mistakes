using Npgsql;

class Repo {
    void Run(NpgsqlConnection conn, bool flag) {
        var cmd = new NpgsqlCommand("SELECT 1", conn);
        if (flag) {
            cmd.CommandText = "SELECT 2";
        }
        cmd.ExecuteReader();

        var second = new NpgsqlCommand("SELECT 3", conn);
        var alias = second;
        while (flag) {
            alias.CommandText = "SELECT 4";
            break;
        }
        second.ExecuteReader();

        var stable = new NpgsqlCommand("SELECT 5", conn);
        if (flag) {
            stable.CommandTimeout = 30;
        }
        stable.ExecuteReader();

        if (flag) {
            stable = new NpgsqlCommand("SELECT 6", conn);
        }
        stable.ExecuteReader();
    }
}

using Npgsql;
using System.Text;

class LoopMutations {
    void Replace(ref NpgsqlCommand cmd) {
        cmd.CommandText = "SELECT 1 OFFSET 1";
    }

    void Run(NpgsqlConnection conn, bool again) {
        var cmd = new NpgsqlCommand("SELECT 1", conn);
        while (again) {
            cmd.ExecuteReader();
            Replace(ref cmd);
            cmd.ExecuteReader();
        }
        var builder = new StringBuilder("SELECT 2");
        do {
            var before = new NpgsqlCommand(builder.ToString(), conn);
            before.ExecuteReader();
            builder.Append(" OFFSET 1");
            var after = new NpgsqlCommand(builder.ToString(), conn);
            after.ExecuteReader();
        } while (again);
        var stable = new NpgsqlCommand("SELECT 3 OFFSET 3", conn);
        for (int i = 0; i < 2; i++) {
            stable.ExecuteReader();
            builder.Append(" ");
            stable.ExecuteReader();
        }
    }
}

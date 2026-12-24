using Npgsql;

class PreprocessorRepo {
    void Run(NpgsqlConnection conn) {
        var before = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
        before.ExecuteReader();

        var cleanBefore = new NpgsqlCommand("SELECT 2", conn);
        cleanBefore.ExecuteReader();

        NpgsqlCommand cmd;
#if USE_OFFSET
        cmd = new NpgsqlCommand("SELECT 3 OFFSET 1", conn);
        cmd.ExecuteReader();
#else
        cmd = new NpgsqlCommand("SELECT 4", conn);
        cmd.ExecuteReader();
#endif
        cmd.ExecuteReader();

        cmd = new NpgsqlCommand("SELECT 5 OFFSET 1", conn);
        cmd.ExecuteReader();
    }
}

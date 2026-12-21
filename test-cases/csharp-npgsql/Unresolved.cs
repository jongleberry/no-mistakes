class Cases {
    void Run(Npgsql.NpgsqlConnection conn, Npgsql.NpgsqlCommand parameter, dynamic other) {
        parameter.ExecuteReader();
        other.Command.ExecuteScalar();
        Build().ExecuteReader();
        new LocalCommand().ExecuteReader();
        conn.ExecuteReader();
        new Npgsql.NpgsqlCommand("SELECT 1").ExecuteReader();
        new Npgsql.NpgsqlCommand("SELECT 2", other).ExecuteReader();
        new Npgsql.NpgsqlCommand("SELECT 3", conn, other).ExecuteReader();
        parameter?.ExecuteScalar();
        other[parameter.ExecuteScalar()] = 1;
        Npgsql.NpgsqlCommand cmd = new("SELECT 4", conn, null);
        cmd.ExecuteReader();
        cmd.Transaction = (null);
        cmd.ExecuteReader();
        ExecuteReader();
        new Npgsql.NpgsqlCommand("SELECT 5", conn) { Transaction = null }.ExecuteReader();
    }
    Cases(dynamic cmd) : base(cmd.ExecuteScalar()) {}
}

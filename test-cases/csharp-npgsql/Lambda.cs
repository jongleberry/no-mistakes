using Npgsql;

class Repo {
    void Run(NpgsqlConnection conn) {
        var cmd = new NpgsqlCommand("SELECT 1", conn);
        System.Action change = () => cmd.CommandText = "SELECT 1 OFFSET 10";
        change();
        cmd.ExecuteReader();

        var second = new NpgsqlCommand("SELECT 2", conn);
        System.Action update = delegate { second.CommandText = "SELECT 2 OFFSET 20"; };
        update();
        second.ExecuteReader();

        var third = new NpgsqlCommand("SELECT 3", conn);
        void Replace() { third.CommandText = "SELECT 3 OFFSET 30"; }
        Replace();
        third.ExecuteReader();
    }
}

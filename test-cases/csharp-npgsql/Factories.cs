using Npgsql;
using static Helpers;

class Repo {
    void Run() {
        var cmd = MakeCommand();
        cmd.ExecuteReader();
        Helpers.MakeCommand().ExecuteScalar();
        var alias = cmd;
        alias.ExecuteNonQuery();
        MakeCommand().Configure().ExecuteReader();
    }
}

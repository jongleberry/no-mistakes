using Npgsql;

class Choices {
    void CaseBlockOffset(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) { case 1: { cmd.CommandText = "SELECT 1 OFFSET 1"; break; } default: break; }
        cmd.ExecuteReader();
    }
    void CaseBlockClean(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) { case 1: { cmd.CommandText = "SELECT 1"; break; } default: break; }
        cmd.ExecuteReader();
    }
    void BreakBlockOffset(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 1 OFFSET 1"; if (flag) { break; } cmd.CommandText = "SELECT 2"; break; default: break; }
        cmd.ExecuteReader();
    }
    void BreakBlockClean(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 1"; if (flag) { break; } cmd.CommandText = "SELECT 2"; break; default: break; }
        cmd.ExecuteReader();
    }
    void NestedLoopOffset(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 1 OFFSET 1"; while (flag) { break; } break; default: break; }
        cmd.ExecuteReader();
    }
    void NestedLoopClean(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 1"; while (flag) { break; } break; default: break; }
        cmd.ExecuteReader();
    }
    void NestedSwitchOffset(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 1 OFFSET 1"; switch (mode) { default: break; } break; default: break; }
        cmd.ExecuteReader();
    }
    void NestedSwitchClean(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 1"; switch (mode) { default: break; } break; default: break; }
        cmd.ExecuteReader();
    }
    void MixedOffset(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        if (flag) cmd.CommandText = "SELECT 1 OFFSET 1"; else cmd.CommandText = text;
        cmd.ExecuteReader();
    }
    void MixedClean(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        if (flag) cmd.CommandText = "SELECT 1"; else cmd.CommandText = "SELECT 2";
        cmd.ExecuteReader();
    }
    void NoElseOffset(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
        if (flag) cmd.CommandText = "SELECT 2";
        cmd.ExecuteReader();
    }
    void NoElseClean(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 1", conn);
        if (flag) cmd.CommandText = "SELECT 2";
        cmd.ExecuteReader();
    }
    void NoDefaultOffset(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 2"; break; }
        cmd.ExecuteReader();
    }
    void NoDefaultClean(NpgsqlConnection conn, bool flag, int mode, string text) {
        var cmd = new NpgsqlCommand("SELECT 1", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 2"; break; }
        cmd.ExecuteReader();
    }
}

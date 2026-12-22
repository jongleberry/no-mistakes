using Npgsql;

class Flow {
    void Run(NpgsqlConnection conn, bool flag, int[] items) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        if (flag) { cmd.CommandText = "SELECT 1 OFFSET 1"; }
        else { cmd.CommandText = "SELECT 2"; }
        cmd.ExecuteReader();
        switch (items.Length) {
            case 1: cmd.CommandText = "SELECT 3 OFFSET 1"; break;
            default: cmd.CommandText = "SELECT 4"; break;
        }
        cmd.ExecuteReader();
        var value = flag switch {
            true => (cmd.CommandText = "SELECT 5 OFFSET 1"),
            _ => (cmd.CommandText = "SELECT 6")
        };
        cmd.ExecuteReader();
        try { cmd.CommandText = "SELECT 7 OFFSET 1"; }
        catch { cmd.CommandText = "SELECT 8"; }
        cmd.ExecuteReader();
        cmd.CommandText = "SELECT 9";
        for (int i = 0; i < items.Length; i++) {
            var a = cmd;
            a.CommandText = "SELECT 10 OFFSET 1";
        }
        cmd.ExecuteReader();
        cmd.CommandText = "SELECT 11";
        foreach (var item in items) {
            var b = cmd;
            b.CommandText = "SELECT 12 OFFSET 1";
        }
        cmd.ExecuteReader();
        cmd.CommandText = "SELECT 13";
        do {
            var c = cmd;
            c.CommandText = "SELECT 14 OFFSET 1";
        } while (flag);
        cmd.ExecuteReader();
    }
}

class Exits {
    void Run(NpgsqlConnection conn, bool flag, int mode) {
        var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
        try {
            if (flag) throw new System.Exception();
            cmd.CommandText = "SELECT 2";
        } finally {
            cmd.ExecuteReader();
        }
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 3 OFFSET 3";
                if (flag) break;
                cmd.CommandText = "SELECT 4";
                break;
            default:
                cmd.CommandText = "SELECT 5";
                break;
        }
        cmd.ExecuteReader();
    }
}

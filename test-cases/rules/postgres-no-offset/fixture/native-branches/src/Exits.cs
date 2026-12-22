using Npgsql;
using System;

class Exits {
    void ElseIfOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1 OFFSET 1";
                if (a) Console.WriteLine(mode); else if (b) { break; }
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void ElseIfClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1";
                if (a) Console.WriteLine(mode); else if (b) { break; }
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void NestedOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1 OFFSET 1";
                if (a) if (b) break;
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void NestedClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1";
                if (a) if (b) break;
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void TryOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1 OFFSET 1";
                try { if (a) break; } catch { throw; }
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void TryClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1";
                try { if (a) break; } catch { throw; }
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void UsingOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1 OFFSET 1";
                using (var reader = new System.IO.StringReader("data")) { if (a) break; }
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void UsingClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1";
                using (var reader = new System.IO.StringReader("data")) { if (a) break; }
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void LockOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1 OFFSET 1";
                lock (conn) { if (a) break; }
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void LockClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1";
                lock (conn) { if (a) break; }
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void CheckedOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1 OFFSET 1";
                checked { if (a) break; }
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void CheckedClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        switch (mode) {
            case 1:
                cmd.CommandText = "SELECT 1";
                checked { if (a) break; }
                cmd.CommandText = "SELECT 2";
                break;
        }
        cmd.ExecuteReader();
    }
    void BranchReturnOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4 OFFSET 1", conn);
        if (a) { cmd.CommandText = "SELECT 3 OFFSET 2"; return; }
        cmd.ExecuteReader();
    }
    void BranchReturnClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4", conn);
        if (a) { cmd.CommandText = "SELECT 3 OFFSET 2"; return; }
        cmd.ExecuteReader();
    }
    void CaseReturnOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4 OFFSET 1", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 3 OFFSET 2"; return; default: break; }
        cmd.ExecuteReader();
    }
    void CaseReturnClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 3 OFFSET 2"; return; default: break; }
        cmd.ExecuteReader();
    }
    void CatchReturnOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4 OFFSET 1", conn);
        try { Console.WriteLine(mode); } catch { cmd.CommandText = "SELECT 3 OFFSET 2"; return; }
        cmd.ExecuteReader();
    }
    void CatchReturnClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4", conn);
        try { Console.WriteLine(mode); } catch { cmd.CommandText = "SELECT 3 OFFSET 2"; return; }
        cmd.ExecuteReader();
    }
    void BranchThrowOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4 OFFSET 1", conn);
        if (a) { cmd.CommandText = "SELECT 3 OFFSET 2"; throw new InvalidOperationException(); }
        cmd.ExecuteReader();
    }
    void BranchThrowClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4", conn);
        if (a) { cmd.CommandText = "SELECT 3 OFFSET 2"; throw new InvalidOperationException(); }
        cmd.ExecuteReader();
    }
    void CaseThrowOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4 OFFSET 1", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 3 OFFSET 2"; throw new InvalidOperationException(); default: break; }
        cmd.ExecuteReader();
    }
    void CaseThrowClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4", conn);
        switch (mode) { case 1: cmd.CommandText = "SELECT 3 OFFSET 2"; throw new InvalidOperationException(); default: break; }
        cmd.ExecuteReader();
    }
    void CatchThrowOffset(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4 OFFSET 1", conn);
        try { Console.WriteLine(mode); } catch { cmd.CommandText = "SELECT 3 OFFSET 2"; throw; }
        cmd.ExecuteReader();
    }
    void CatchThrowClean(NpgsqlConnection conn, bool a, bool b, int mode) {
        var cmd = new NpgsqlCommand("SELECT 4", conn);
        try { Console.WriteLine(mode); } catch { cmd.CommandText = "SELECT 3 OFFSET 2"; throw; }
        cmd.ExecuteReader();
    }
    void Unknown(NpgsqlConnection conn, string text) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        unsafe { cmd.CommandText = text; }
        cmd.ExecuteReader();
    }
    void UnknownClean(NpgsqlConnection conn) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        unsafe { Console.WriteLine(conn); }
        cmd.ExecuteReader();
    }
}

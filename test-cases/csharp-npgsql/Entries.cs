using Npgsql;
using System;

class Entries {
    void ConstOffset(NpgsqlConnection conn, string[] names) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        const int n = 10;
        cmd.CommandText = "SELECT 1 OFFSET 1";
        cmd.ExecuteReader();
    }
    void ConstClean(NpgsqlConnection conn, string[] names) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        const int n = 10;
        cmd.CommandText = "SELECT 1";
        cmd.ExecuteReader();
    }
    void NullableOffset(NpgsqlConnection conn, string[] names) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        foreach (string? item in names) { Console.WriteLine(item); }
        cmd.CommandText = "SELECT 1 OFFSET 1";
        cmd.ExecuteReader();
    }
    void NullableClean(NpgsqlConnection conn, string[] names) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        foreach (string? item in names) { Console.WriteLine(item); }
        cmd.CommandText = "SELECT 1";
        cmd.ExecuteReader();
    }
    void QualifiedOffset(NpgsqlConnection conn, string[] names) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        foreach (global::System.String item in names) { Console.WriteLine(item); }
        cmd.CommandText = "SELECT 1 OFFSET 1";
        cmd.ExecuteReader();
    }
    void QualifiedClean(NpgsqlConnection conn, string[] names) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        foreach (global::System.String item in names) { Console.WriteLine(item); }
        cmd.CommandText = "SELECT 1";
        cmd.ExecuteReader();
    }
    void InferredOffset(NpgsqlConnection conn, string[] names) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        foreach (var item in names) { Console.WriteLine(item); }
        cmd.CommandText = "SELECT 1 OFFSET 1";
        cmd.ExecuteReader();
    }
    void InferredClean(NpgsqlConnection conn, string[] names) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        foreach (var item in names) { Console.WriteLine(item); }
        cmd.CommandText = "SELECT 1";
        cmd.ExecuteReader();
    }
    void AfterReturnOffset(NpgsqlConnection conn, int mode) {
        Run(); return;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
            cmd.ExecuteReader();
        }
    }
    void AfterReturnClean(NpgsqlConnection conn, int mode) {
        Run(); return;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1", conn);
            cmd.ExecuteReader();
        }
    }
    void AfterThrowOffset(NpgsqlConnection conn, int mode) {
        Run(); throw new Exception();
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
            cmd.ExecuteReader();
        }
    }
    void AfterThrowClean(NpgsqlConnection conn, int mode) {
        Run(); throw new Exception();
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1", conn);
            cmd.ExecuteReader();
        }
    }
    void AfterBreakOffset(NpgsqlConnection conn, int mode) {
        switch (mode) { case 1: Run(); break;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
            cmd.ExecuteReader();
        }
         }
    }
    void AfterBreakClean(NpgsqlConnection conn, int mode) {
        switch (mode) { case 1: Run(); break;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1", conn);
            cmd.ExecuteReader();
        }
         }
    }
    void AfterTryOffset(NpgsqlConnection conn, int mode) {
        try { Run(); return;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
            cmd.ExecuteReader();
        }
         } catch { throw; }
    }
    void AfterTryClean(NpgsqlConnection conn, int mode) {
        try { Run(); return;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1", conn);
            cmd.ExecuteReader();
        }
         } catch { throw; }
    }
    void AfterCatchOffset(NpgsqlConnection conn, int mode) {
        try { throw new Exception(); } catch { Run(); return;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
            cmd.ExecuteReader();
        }
         }
    }
    void AfterCatchClean(NpgsqlConnection conn, int mode) {
        try { throw new Exception(); } catch { Run(); return;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1", conn);
            cmd.ExecuteReader();
        }
         }
    }
    void AfterFinallyOffset(NpgsqlConnection conn, int mode) {
        try { Console.WriteLine(mode); } finally { Run(); throw new Exception();
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
            cmd.ExecuteReader();
        }
         }
    }
    void AfterFinallyClean(NpgsqlConnection conn, int mode) {
        try { Console.WriteLine(mode); } finally { Run(); throw new Exception();
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1", conn);
            cmd.ExecuteReader();
        }
         }
    }
    void AfterUsingOffset(NpgsqlConnection conn, int mode) {
        using (var r = new System.IO.StringReader("x")) { Run(); return;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
            cmd.ExecuteReader();
        }
         }
    }
    void AfterUsingClean(NpgsqlConnection conn, int mode) {
        using (var r = new System.IO.StringReader("x")) { Run(); return;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1", conn);
            cmd.ExecuteReader();
        }
         }
    }
    void AfterLockOffset(NpgsqlConnection conn, int mode) {
        lock (conn) { Run(); return;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
            cmd.ExecuteReader();
        }
         }
    }
    void AfterLockClean(NpgsqlConnection conn, int mode) {
        lock (conn) { Run(); return;
        void Run() {
            var cmd = new NpgsqlCommand("SELECT 1", conn);
            cmd.ExecuteReader();
        }
         }
    }
    void LabelOffset(NpgsqlConnection conn, bool ready) {
        var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
        if (ready) goto read;
        return;
        read: cmd.ExecuteReader();
    }
    void LabelClean(NpgsqlConnection conn, bool ready) {
        var cmd = new NpgsqlCommand("SELECT 1", conn);
        if (ready) goto read;
        return;
        read: cmd.ExecuteReader();
    }
}

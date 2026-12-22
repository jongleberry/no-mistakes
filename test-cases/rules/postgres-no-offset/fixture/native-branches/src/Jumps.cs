using Npgsql;
using System.Collections.Generic;

class Jumps {
    void StackedOffset(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 3 OFFSET 2", conn);
        switch (mode) {
            case 1: case 2: cmd.CommandText = "SELECT 1 OFFSET 1"; break;
            default: cmd.CommandText = "SELECT 2"; break;
        }
        cmd.ExecuteReader();
    }
    void StackedClean(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 3 OFFSET 2", conn);
        switch (mode) {
            case 1: case 2: cmd.CommandText = "SELECT 1"; break;
            default: cmd.CommandText = "SELECT 2"; break;
        }
        cmd.ExecuteReader();
    }
    void StackedDefaultOffset(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 3 OFFSET 2", conn);
        switch (mode) {
            default: case 2: cmd.CommandText = "SELECT 1 OFFSET 1"; break;
        }
        cmd.ExecuteReader();
    }
    void StackedDefaultClean(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 3 OFFSET 2", conn);
        switch (mode) {
            default: case 2: cmd.CommandText = "SELECT 1"; break;
        }
        cmd.ExecuteReader();
    }
    void NoDefaultOffset(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
        switch (mode) {
            case 1: case 2: cmd.CommandText = "SELECT 1"; break;
        }
        cmd.ExecuteReader();
    }
    void NoDefaultClean(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 1", conn);
        switch (mode) {
            case 1: case 2: cmd.CommandText = "SELECT 1"; break;
        }
        cmd.ExecuteReader();
    }
    void IfOffset(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        for (int i = 0; i < mode; i++) {
            cmd.CommandText = "SELECT 1 OFFSET 1";
            if (skip) { cmd.CommandText = "SELECT 3 OFFSET 2"; continue; }
            cmd.ExecuteReader();
        }
    }
    void IfClean(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        for (int i = 0; i < mode; i++) {
            cmd.CommandText = "SELECT 1";
            if (skip) { cmd.CommandText = "SELECT 3 OFFSET 2"; continue; }
            cmd.ExecuteReader();
        }
    }
    void SwitchOffset(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        while (mode-- > 0) {
            cmd.CommandText = "SELECT 1 OFFSET 1";
            switch (mode) { case 1: cmd.CommandText = "SELECT 3 OFFSET 2"; continue; default: break; }
            cmd.ExecuteReader();
        }
    }
    void SwitchClean(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        while (mode-- > 0) {
            cmd.CommandText = "SELECT 1";
            switch (mode) { case 1: cmd.CommandText = "SELECT 3 OFFSET 2"; continue; default: break; }
            cmd.ExecuteReader();
        }
    }
    void FinallyOffset(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        while (mode-- > 0) {
            cmd.CommandText = "SELECT 1 OFFSET 1";
            try { if (skip) { cmd.CommandText = "SELECT 3 OFFSET 2"; continue; } } finally { System.Console.WriteLine(mode); }
            cmd.ExecuteReader();
        }
    }
    void FinallyClean(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        while (mode-- > 0) {
            cmd.CommandText = "SELECT 1";
            try { if (skip) { cmd.CommandText = "SELECT 3 OFFSET 2"; continue; } } finally { System.Console.WriteLine(mode); }
            cmd.ExecuteReader();
        }
    }
    void EachOffset(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        foreach (var value in new[] { mode, 1 }) {
            cmd.CommandText = "SELECT 1 OFFSET 1";
            if (value == 1) { cmd.CommandText = "SELECT 3 OFFSET 2"; continue; }
            cmd.ExecuteReader();
        }
    }
    void EachClean(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        foreach (var value in new[] { mode, 1 }) {
            cmd.CommandText = "SELECT 1";
            if (value == 1) { cmd.CommandText = "SELECT 3 OFFSET 2"; continue; }
            cmd.ExecuteReader();
        }
    }
    void DoOffset(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        do {
            cmd.CommandText = "SELECT 1 OFFSET 1";
            if (skip) { cmd.CommandText = "SELECT 3 OFFSET 2"; continue; }
            cmd.ExecuteReader();
        } while (--mode > 0);
    }
    void DoClean(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        do {
            cmd.CommandText = "SELECT 1";
            if (skip) { cmd.CommandText = "SELECT 3 OFFSET 2"; continue; }
            cmd.ExecuteReader();
        } while (--mode > 0);
    }
    void UsingOffset(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        while (mode-- > 0) {
            cmd.CommandText = "SELECT 1 OFFSET 1";
            using (var buffer = new System.IO.StringReader("sample")) { if (skip) { cmd.CommandText = "SELECT 3 OFFSET 2"; continue; } }
            cmd.ExecuteReader();
        }
    }
    void UsingClean(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        while (mode-- > 0) {
            cmd.CommandText = "SELECT 1";
            using (var buffer = new System.IO.StringReader("sample")) { if (skip) { cmd.CommandText = "SELECT 3 OFFSET 2"; continue; } }
            cmd.ExecuteReader();
        }
    }
    IEnumerable<int> StopOffset(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 1 OFFSET 1", conn);
        if (skip) { cmd.CommandText = "SELECT 3 OFFSET 2"; yield break; }
        cmd.ExecuteReader();
        yield return mode;
    }
    IEnumerable<int> StopClean(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 1", conn);
        if (skip) { cmd.CommandText = "SELECT 3 OFFSET 2"; yield break; }
        cmd.ExecuteReader();
        yield return mode;
    }
    IEnumerable<int> ResumeOffset(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        cmd.CommandText = "SELECT 1 OFFSET 1";
        yield return mode;
        cmd.ExecuteReader();
    }
    IEnumerable<int> ResumeClean(NpgsqlConnection conn, int mode, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 0", conn);
        cmd.CommandText = "SELECT 1";
        yield return mode;
        cmd.ExecuteReader();
    }
    void Jump(NpgsqlConnection conn, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 1", conn);
        if (skip) goto read;
        cmd.CommandText = "SELECT 2 OFFSET 1";
        read: cmd.ExecuteReader();
    }
    void JumpClean(NpgsqlConnection conn, bool skip) {
        var cmd = new NpgsqlCommand("SELECT 1", conn);
        if (skip) goto read;
        System.Console.WriteLine(skip);
        read: cmd.ExecuteReader();
    }
}

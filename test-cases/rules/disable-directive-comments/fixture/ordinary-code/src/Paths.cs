class Paths
{
    const string Root = @"C:\temp\";

    int Pick(bool open) { // no-mistakes-disable-line complexity: two states
        return open ? 1 : 2;
    }

    int Drain(int n) { while (n-- > 0) { } return n; } // no-mistakes-disable-line complexity: one loop

    int One() { // no-mistakes-disable-line complexity: no longer needed
        return 1;
    }
}

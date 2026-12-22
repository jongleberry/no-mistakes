class NonTsFactoryUse
{
    void Run()
    {
        var tx = openTransaction();
        var cmd = tx.CreateCommand();
        cmd.CommandText = "SELECT 1";
        cmd.ExecuteReader();
    }
}

using Npgsql;

class FactoryEvidence
{
    void Run(dynamic unknownConnection, NpgsqlCommand provenCommand, DatabaseCommand replacementParameter, DatabaseCommand untouchedParameter)
    {
        new Cache().ExecuteReader();
        MakeSearchIndex().ExecuteReader();
        var index = MakeSearchIndex();
        index.ExecuteReader();
        var configured = MakePostgresCommand();
        configured.ExecuteReader();
        DatabaseCommand annotated = MakeDatabaseCommand();
        annotated.ExecuteScalar();
        NpgsqlCommand direct = MakeUnknownCommand();
        direct.ExecuteNonQueryAsync();
        var constructed = new DatabaseCommand();
        constructed.ExecuteNonQueryAsync();
        var lifecycle = unknownConnection.CreateCommand();
        lifecycle.ExecuteReader();
        var fromProven = provenCommand.Customize();
        fromProven.ExecuteReader();
        DatabaseCommand implicitConstructed = new();
        implicitConstructed.ExecuteNonQueryAsync();
        var searchSource = MakeSearchDataSource();
        var searchCommand = searchSource.CreateCommand();
        searchCommand.ExecuteReader();
        var dataSource = MakePostgresDataSource();
        var lifecycleCommand = dataSource.CreateCommand();
        lifecycleCommand.ExecuteReader();
        NpgsqlCommand uninitialized;
        uninitialized = GetCommand();
        uninitialized.ExecuteReader();
        replacementParameter = MakeReplacementCommand();
        replacementParameter.ExecuteReader();
        untouchedParameter.ExecuteScalar();
    }
}

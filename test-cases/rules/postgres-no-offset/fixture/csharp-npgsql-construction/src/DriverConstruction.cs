using Npgsql;

class DriverConstruction
{
    async Task Run(string cs, IServiceProvider sp)
    {
        var built = new NpgsqlDataSourceBuilder(cs).Build();
        var builtConnection = built.OpenConnection();
        var builtCommand = builtConnection.CreateCommand();
        builtCommand.CommandText = "SELECT id FROM accounts OFFSET 10";
        builtCommand.ExecuteReader();

        var slim = new NpgsqlSlimDataSourceBuilder(cs).Build();
        var slimConnection = await slim.OpenConnectionAsync();
        var slimCommand = slimConnection.CreateCommand();
        slimCommand.CommandText = "SELECT id FROM accounts OFFSET 20";
        await slimCommand.ExecuteNonQueryAsync();

        var created = NpgsqlDataSource.Create(cs);
        var createdConnection = await created.OpenConnectionAsync();
        var createdCommand = createdConnection.CreateCommand();
        createdCommand.CommandText = "SELECT id FROM accounts OFFSET 30";
        await createdCommand.ExecuteReaderAsync();

        var direct = new NpgsqlConnection(cs);
        await direct.OpenAsync();
        var directCommand = direct.CreateCommand();
        directCommand.CommandText = "SELECT id FROM accounts OFFSET 40";
        directCommand.ExecuteScalar();

        var injected = sp.GetRequiredService<NpgsqlDataSource>();
        var injectedConnection = injected.OpenConnection();
        var injectedCommand = injectedConnection.CreateCommand();
        injectedCommand.CommandText = "SELECT id FROM accounts OFFSET 50";
        injectedCommand.ExecuteReader();

        NpgsqlConnection annotated = OpenUnknownConnection();
        var annotatedCommand = annotated.CreateCommand();
        annotatedCommand.CommandText = "SELECT id FROM accounts OFFSET 60";
        annotatedCommand.ExecuteReader();

        new Cache().ExecuteReader();
        MakeSearchIndex().ExecuteReader();
        var cache = new Cache();
        cache.ExecuteReader();
        var index = MakeSearchIndex();
        index.ExecuteReader();
    }
}

using Npgsql;

class BatchReceivers
{
    private readonly NpgsqlConnection _connection;

    void Run(string cs)
    {
        var connection = new NpgsqlConnection(cs);
        var constructed = new NpgsqlBatch(connection);
        constructed.ExecuteReader();

        var created = _connection.CreateBatch();
        created.ExecuteReader();
    }
}

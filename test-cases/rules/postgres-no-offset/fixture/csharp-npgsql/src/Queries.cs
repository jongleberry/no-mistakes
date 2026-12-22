using Npgsql;
using Pg = Npgsql;

namespace SyntheticApp;

public sealed class AccountRepository
{
    public async Task RunQueries(string cs, int page, object unknownConn, object unknownTx, dynamic unknownCmd)
    {
        await using var conn = new NpgsqlConnection(cs);
        await using var tx = await conn.BeginTransactionAsync();

        await using var explicitCmd = new NpgsqlCommand("SELECT * FROM accounts LIMIT 10", conn);
        await explicitCmd.ExecuteReaderAsync();

        await using var boundedCmd = new NpgsqlCommand("SELECT id FROM accounts", conn);
        await boundedCmd.ExecuteReaderAsync();

        await using var offsetCmd = new NpgsqlCommand("SELECT id FROM accounts LIMIT 10 OFFSET 5", conn, tx);
        await offsetCmd.ExecuteReaderAsync();

        await using var uuidCmd = new NpgsqlCommand(
            "SELECT id FROM accounts WHERE LOWER(id::text) = 'abc' LIMIT 1",
            conn
        );
        await uuidCmd.ExecuteReaderAsync();

        await using var ds = Pg.NpgsqlDataSource.Create(cs);
        await using var verbatimCmd = ds.CreateCommand(@"SELECT id
FROM accounts
LIMIT 10
OFFSET 20");
        await verbatimCmd.ExecuteNonQueryAsync();

        using var createdCmd = conn.CreateCommand();
        createdCmd.Transaction = tx;
        createdCmd.CommandText = "SELECT id FROM accounts LIMIT 10 OFFSET 30";
        createdCmd.ExecuteScalar();

        using var interpolatedCmd = new NpgsqlCommand($"SELECT id FROM accounts LIMIT 10 OFFSET {page}", conn);
        interpolatedCmd.ExecuteReader();

        using var unconfiguredCmd = new NpgsqlCommand("SELECT id FROM accounts LIMIT 10 OFFSET 35", conn);
        await unconfiguredCmd.ExecuteScalarAsync();

        using var badTxCmd = new NpgsqlCommand("SELECT id FROM accounts LIMIT 10 OFFSET 40", conn, unknownTx);
        badTxCmd.ExecuteReader();

        using var badConnCmd = new NpgsqlCommand("SELECT id FROM accounts LIMIT 10 OFFSET 50", unknownConn);
        badConnCmd.ExecuteReader();

        using var noConnCmd = new NpgsqlCommand("SELECT id FROM accounts LIMIT 10 OFFSET 60");
        noConnCmd.ExecuteReader();

        var alias = unknownCmd;
        alias.ExecuteReader();

        var reassigned = conn;
        reassigned = (NpgsqlConnection)unknownConn;
        using var staticallyTypedCmd = new NpgsqlCommand("SELECT id FROM accounts LIMIT 10 OFFSET 70", reassigned);
        staticallyTypedCmd.ExecuteReader();
    }
}

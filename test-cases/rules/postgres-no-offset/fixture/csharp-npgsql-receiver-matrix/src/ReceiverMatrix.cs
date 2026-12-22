using Npgsql;
using System.Data.Common;

class ReceiverMatrix
{
    private readonly NpgsqlDataSource _source;

    async Task Run(NpgsqlDataSource parameterSource, string cs)
    {
        var localSource = NpgsqlDataSource.Create(cs);

        var localVarConnection = await localSource.OpenConnectionAsync();
        var localVarCommand = localVarConnection.CreateCommand();
        localVarCommand.CommandText = "SELECT id FROM accounts OFFSET 101";
        localVarCommand.ExecuteReader();

        var localExplicitConnection = await localSource.OpenConnectionAsync();
        DbCommand localExplicitCommand = localExplicitConnection.CreateCommand();
        localExplicitCommand.CommandText = "SELECT id FROM accounts OFFSET 102";
        await localExplicitCommand.ExecuteReaderAsync();

        var localCaVarConnection = await localSource.OpenConnectionAsync().ConfigureAwait(false);
        var localCaVarCommand = localCaVarConnection.CreateCommand();
        localCaVarCommand.CommandText = "SELECT id FROM accounts OFFSET 103";
        localCaVarCommand.ExecuteNonQuery();

        var localCaExplicitConnection = await localSource.OpenConnectionAsync().ConfigureAwait(false);
        DbCommand localCaExplicitCommand = localCaExplicitConnection.CreateCommand();
        localCaExplicitCommand.CommandText = "SELECT id FROM accounts OFFSET 104";
        await localCaExplicitCommand.ExecuteNonQueryAsync();

        var parameterVarConnection = await parameterSource.OpenConnectionAsync();
        var parameterVarCommand = parameterVarConnection.CreateCommand();
        parameterVarCommand.CommandText = "SELECT id FROM accounts OFFSET 105";
        parameterVarCommand.ExecuteScalar();

        var parameterExplicitConnection = await parameterSource.OpenConnectionAsync();
        DbCommand parameterExplicitCommand = parameterExplicitConnection.CreateCommand();
        parameterExplicitCommand.CommandText = "SELECT id FROM accounts OFFSET 106";
        await parameterExplicitCommand.ExecuteScalarAsync();

        var parameterCaVarConnection = await parameterSource.OpenConnectionAsync().ConfigureAwait(false);
        var parameterCaVarCommand = parameterCaVarConnection.CreateCommand();
        parameterCaVarCommand.CommandText = "SELECT id FROM accounts OFFSET 107";
        parameterCaVarCommand.ExecuteReader();

        var parameterCaExplicitConnection = await parameterSource.OpenConnectionAsync().ConfigureAwait(false);
        DbCommand parameterCaExplicitCommand = parameterCaExplicitConnection.CreateCommand();
        parameterCaExplicitCommand.CommandText = "SELECT id FROM accounts OFFSET 108";
        await parameterCaExplicitCommand.ExecuteReaderAsync();

        var fieldVarConnection = await _source.OpenConnectionAsync();
        var fieldVarCommand = fieldVarConnection.CreateCommand();
        fieldVarCommand.CommandText = "SELECT id FROM accounts OFFSET 109";
        fieldVarCommand.ExecuteNonQuery();

        var fieldExplicitConnection = await _source.OpenConnectionAsync();
        DbCommand fieldExplicitCommand = fieldExplicitConnection.CreateCommand();
        fieldExplicitCommand.CommandText = "SELECT id FROM accounts OFFSET 110";
        await fieldExplicitCommand.ExecuteNonQueryAsync();

        var fieldCaVarConnection = await _source.OpenConnectionAsync().ConfigureAwait(false);
        var fieldCaVarCommand = fieldCaVarConnection.CreateCommand();
        fieldCaVarCommand.CommandText = "SELECT id FROM accounts OFFSET 111";
        fieldCaVarCommand.ExecuteScalar();

        var fieldCaExplicitConnection = await _source.OpenConnectionAsync().ConfigureAwait(false);
        DbCommand fieldCaExplicitCommand = fieldCaExplicitConnection.CreateCommand();
        fieldCaExplicitCommand.CommandText = "SELECT id FROM accounts OFFSET 112";
        await fieldCaExplicitCommand.ExecuteScalarAsync();

        new Cache().ExecuteReader();
        MakeSearchIndex().ExecuteReader();
        var cacheAlias = new Cache();
        cacheAlias.ExecuteReader();
        var searchAlias = MakeSearchIndex();
        searchAlias.ExecuteReader();
    }
}

using Npgsql;

class ReviewCases {
    async Task Run(NpgsqlConnection conn) {
        DatabaseCommand typed = new ConcreteDatabaseCommand();
        typed.ExecuteReader();

        var concrete = new ConcreteDatabaseCommand();
        DatabaseCommand aliased = concrete;
        aliased.ExecuteNonQuery();

        var chained = conn.Prepare().Finish();
        chained.ExecuteScalar();

        NpgsqlCommand reassigned = conn.CreateCommand();
        reassigned = ReconnectCommand();
        reassigned.ExecuteReader();

        DatabaseCommand reassignedCustom = new ConcreteDatabaseCommand();
        reassignedCustom = ReconnectCommand();
        reassignedCustom.ExecuteNonQuery();

        var reassignedInferred = new ConcreteDatabaseCommand();
        reassignedInferred = ReconnectCommand();
        reassignedInferred.ExecuteNonQuery();

        var inferredAlias = reassignedInferred;
        inferredAlias = ReconnectCommand();
        inferredAlias.ExecuteNonQuery();

        dynamic reassignedDynamic = new ConcreteDatabaseCommand();
        reassignedDynamic = ReconnectCommand();
        reassignedDynamic.ExecuteNonQuery();

        DatabaseCommand reassignedNull = new ConcreteDatabaseCommand();
        reassignedNull = null;
        reassignedNull.ExecuteNonQuery();

        NpgsqlCommand provenNull = conn.CreateCommand();
        provenNull = null;
        provenNull.ExecuteReader();

        DatabaseCommand rootedCustom = conn.Prepare().Finish();
        rootedCustom = ReconnectCommand();
        rootedCustom.ExecuteNonQuery();

        var rootedInferred = conn.Prepare().Finish();
        rootedInferred = ReconnectCommand();
        rootedInferred.ExecuteNonQuery();

        var inferredCommand = conn.CreateCommand();
        inferredCommand = null;
        inferredCommand.ExecuteReader();

        var inferredFactoryCommand = conn.CreateCommand();
        inferredFactoryCommand = ReconnectCommand();
        inferredFactoryCommand.ExecuteReader();

        NpgsqlCommand uninitialized;
        uninitialized = GetCommand();
        uninitialized.ExecuteNonQuery();
    }

    void ParameterCases(DatabaseCommand replacementParameter, DatabaseCommand untouchedParameter) {
        replacementParameter = MakeReplacementCommand();
        replacementParameter.ExecuteReader();
        untouchedParameter.ExecuteNonQuery();
    }
}

using Npgsql;

class AnnotatedFactoryUse
{
    void Run()
    {
        NpgsqlConnection annotated = MakeConnection();
        var annotatedCommand = annotated.CreateCommand();
        annotatedCommand.CommandText = "SELECT 1";
        annotatedCommand.ExecuteReader();

        NpgsqlConnection reassigned;
        reassigned = MakeConnection();
        var reassignedCommand = reassigned.CreateCommand();
        reassignedCommand.CommandText = "SELECT 1";
        reassignedCommand.ExecuteReader();

        var casted = (NpgsqlConnection)MakeConnection();
        var castedCommand = casted.CreateCommand();
        castedCommand.CommandText = "SELECT 1";
        castedCommand.ExecuteReader();
    }
}

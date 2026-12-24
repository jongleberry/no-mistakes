using Npgsql;

class ConditionalAccessRepo {
    void Run(NpgsqlCommand command, CommandHolder holder, NpgsqlConnection conn) {
        command?.ExecuteReader();
        holder?.Command?.ExecuteReader();
        conn?.CreateCommand()?.ExecuteReader();
    }
}

class CommandHolder {
    public NpgsqlCommand Command { get; }
}

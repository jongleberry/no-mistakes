using Npgsql;

// Named.cs and Positional.cs hold the same statements on the same lines.
public class Named
{
    public async Task Run(NpgsqlConnection db)
    {
        // The cast belongs to the parameter, so clean.
        await using var cast = new NpgsqlCommand("SELECT title FROM orders WHERE id = @id::uuid", db);
        await cast.ExecuteReaderAsync();
        await using var chain = new NpgsqlCommand("SELECT title FROM orders WHERE id = :id::text::uuid", db);
        await chain.ExecuteReaderAsync();
        await using var call = new NpgsqlCommand("SELECT title FROM orders WHERE account_id = LOWER(@account_id)::uuid", db);
        await call.ExecuteReaderAsync();
        await using var other = new NpgsqlCommand("SELECT id FROM orders WHERE title = @account_id::text", db);
        await other.ExecuteReaderAsync();

        // The cast belongs to the column, so reported.
        await using var column = new NpgsqlCommand("SELECT title FROM orders WHERE id::text = @id", db);
        await column.ExecuteReaderAsync();
        await using var lines = new NpgsqlCommand("""
            SELECT title
            FROM orders
            WHERE id::text = @id
            """, db);
        await lines.ExecuteReaderAsync();
    }
}

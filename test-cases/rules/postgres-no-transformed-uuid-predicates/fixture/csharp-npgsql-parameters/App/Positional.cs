using Npgsql;

// Named.cs and Positional.cs hold the same statements on the same lines.
public class Positional
{
    public async Task Run(NpgsqlConnection db)
    {
        // The cast belongs to the parameter, so clean.
        await using var cast = new NpgsqlCommand("SELECT title FROM orders WHERE id = $1::uuid", db);
        await cast.ExecuteReaderAsync();
        await using var chain = new NpgsqlCommand("SELECT title FROM orders WHERE id = $1::text::uuid", db);
        await chain.ExecuteReaderAsync();
        await using var call = new NpgsqlCommand("SELECT title FROM orders WHERE account_id = LOWER($1)::uuid", db);
        await call.ExecuteReaderAsync();
        await using var other = new NpgsqlCommand("SELECT id FROM orders WHERE title = $1::text", db);
        await other.ExecuteReaderAsync();

        // The cast belongs to the column, so reported.
        await using var column = new NpgsqlCommand("SELECT title FROM orders WHERE id::text = $1", db);
        await column.ExecuteReaderAsync();
        await using var lines = new NpgsqlCommand("""
            SELECT title
            FROM orders
            WHERE id::text = $1
            """, db);
        await lines.ExecuteReaderAsync();
    }
}

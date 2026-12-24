using Npgsql;

// Named.cs and Positional.cs hold the same statements on the same lines.
public class Positional
{
    public async Task Run(NpgsqlConnection db, NpgsqlDataSource source)
    {
        // Keyed, so clean.
        await using var at = new NpgsqlCommand("DELETE FROM orders WHERE id = $1", db);
        await at.ExecuteNonQueryAsync();
        await using var colon = new NpgsqlCommand("DELETE FROM orders WHERE id = $1", db);
        await colon.ExecuteNonQueryAsync();
        await using var tight = new NpgsqlCommand("DELETE FROM orders WHERE id=$1", db);
        await tight.ExecuteNonQueryAsync();
        await using var cast = new NpgsqlCommand("DELETE FROM orders WHERE id = $1::bigint", db);
        await cast.ExecuteNonQueryAsync();
        await using var any = new NpgsqlCommand("DELETE FROM orders WHERE id = ANY($1)", db);
        await any.ExecuteNonQueryAsync();
        await using var update = new NpgsqlCommand("UPDATE orders SET title = $1 WHERE id = $2", db);
        await update.ExecuteNonQueryAsync();
        await using var limit = new NpgsqlCommand("WITH doomed AS (SELECT id FROM orders ORDER BY id LIMIT $1) DELETE FROM orders WHERE id IN (SELECT id FROM doomed)", db);
        await limit.ExecuteNonQueryAsync();
        await using var insert = new NpgsqlCommand("INSERT INTO orders (id, title, tags) VALUES ($1, $2, $3)", db);
        await insert.ExecuteNonQueryAsync();
        await using var verbatim = new NpgsqlCommand(@"DELETE FROM orders
WHERE id = $1", db);
        await verbatim.ExecuteNonQueryAsync();
        await using var raw = new NpgsqlCommand("""
            UPDATE orders
            SET title = $1
            WHERE id = $2
            """, db);
        await raw.ExecuteNonQueryAsync();
        await using var property = db.CreateCommand();
        property.CommandText = "DELETE FROM orders WHERE id = $1";
        await property.ExecuteNonQueryAsync();

        // Concatenated C# literals are not composed yet: advisory only.
        await using var joined = new NpgsqlCommand("DELETE FROM orders " + "WHERE id = $1", db);
        await joined.ExecuteNonQueryAsync();

        // Not keyed, so reported.
        await using var all = new NpgsqlCommand("DELETE FROM orders", db);
        await all.ExecuteNonQueryAsync();
        await using var quoted = new NpgsqlCommand("DELETE FROM orders WHERE title = '@id'", db);
        await quoted.ExecuteNonQueryAsync();
        await using var contains = new NpgsqlCommand("DELETE FROM orders WHERE tags @> $1", db);
        await contains.ExecuteNonQueryAsync();
        await using var comment = new NpgsqlCommand("DELETE FROM orders WHERE title = $1 -- @id", db);
        await comment.ExecuteNonQueryAsync();
        await using var lines = new NpgsqlCommand(@"
UPDATE orders
SET title = $1", db);
        await lines.ExecuteNonQueryAsync();
        await using var rawAll = new NpgsqlCommand("""
            UPDATE orders
            SET title = $1
            WHERE title = $2
            """, db);
        await rawAll.ExecuteNonQueryAsync();

        // Keyed, so clean.
        await using var reversed = new NpgsqlCommand("DELETE FROM orders WHERE $1 = id", db);
        await reversed.ExecuteNonQueryAsync();
        await using var list = new NpgsqlCommand("DELETE FROM orders WHERE id IN ($1, $2)", db);
        await list.ExecuteNonQueryAsync();
        await using var same = new NpgsqlCommand("DELETE FROM orders WHERE id >= $1 AND id <= $1", db);
        await same.ExecuteNonQueryAsync();
        await using var sameColon = new NpgsqlCommand("DELETE FROM orders WHERE id >= $1 AND id <= $1", db);
        await sameColon.ExecuteNonQueryAsync();
        await using var third = new NpgsqlCommand(@"DELETE FROM orders
WHERE title = $1
  AND id = $2", db);
        await third.ExecuteNonQueryAsync();
        await using var letters = new NpgsqlCommand("DELETE FROM orders WHERE title = 'é' AND id = $1", db);
        await letters.ExecuteNonQueryAsync();
        await using var mixed = new NpgsqlCommand("DELETE FROM orders WHERE title = $1 AND id = $2", db);
        await mixed.ExecuteNonQueryAsync();
        await using var created = source.CreateCommand("DELETE FROM orders WHERE id = $1");
        await created.ExecuteNonQueryAsync();

        // Not keyed, or banned, so reported.
        await using var title = new NpgsqlCommand("DELETE FROM orders WHERE title = $1", db);
        await title.ExecuteNonQueryAsync();
        await using var open = new NpgsqlCommand("DELETE FROM orders WHERE id >= $1 AND id <= $2", db);
        await open.ExecuteNonQueryAsync();
        await using var second = new NpgsqlCommand("""
            DELETE FROM orders WHERE id = $1;
            DELETE FROM orders WHERE title = $2
            """, db);
        await second.ExecuteNonQueryAsync();
        await using var skip = new NpgsqlCommand("SELECT id FROM orders ORDER BY id LIMIT 10 OFFSET $1", db);
        await skip.ExecuteNonQueryAsync();
    }
}

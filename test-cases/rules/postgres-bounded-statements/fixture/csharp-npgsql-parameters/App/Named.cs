using Npgsql;

// Named.cs and Positional.cs hold the same statements on the same lines.
public class Named
{
    public async Task Run(NpgsqlConnection db, NpgsqlDataSource source)
    {
        // Keyed, so clean.
        await using var at = new NpgsqlCommand("DELETE FROM orders WHERE id = @id", db);
        await at.ExecuteNonQueryAsync();
        await using var colon = new NpgsqlCommand("DELETE FROM orders WHERE id = :id", db);
        await colon.ExecuteNonQueryAsync();
        await using var tight = new NpgsqlCommand("DELETE FROM orders WHERE id=@id", db);
        await tight.ExecuteNonQueryAsync();
        await using var cast = new NpgsqlCommand("DELETE FROM orders WHERE id = @id::bigint", db);
        await cast.ExecuteNonQueryAsync();
        await using var any = new NpgsqlCommand("DELETE FROM orders WHERE id = ANY(@ids)", db);
        await any.ExecuteNonQueryAsync();
        await using var update = new NpgsqlCommand("UPDATE orders SET title = @title WHERE id = @id", db);
        await update.ExecuteNonQueryAsync();
        await using var limit = new NpgsqlCommand("WITH doomed AS (SELECT id FROM orders ORDER BY id LIMIT @limit) DELETE FROM orders WHERE id IN (SELECT id FROM doomed)", db);
        await limit.ExecuteNonQueryAsync();
        await using var insert = new NpgsqlCommand("INSERT INTO orders (id, title, tags) VALUES (@id, @title, @tags)", db);
        await insert.ExecuteNonQueryAsync();
        await using var verbatim = new NpgsqlCommand(@"DELETE FROM orders
WHERE id = @id", db);
        await verbatim.ExecuteNonQueryAsync();
        await using var raw = new NpgsqlCommand("""
            UPDATE orders
            SET title = @title
            WHERE id = @id
            """, db);
        await raw.ExecuteNonQueryAsync();
        await using var property = db.CreateCommand();
        property.CommandText = "DELETE FROM orders WHERE id = @id";
        await property.ExecuteNonQueryAsync();

        // Concatenated C# literals are not composed yet: advisory only.
        await using var joined = new NpgsqlCommand("DELETE FROM orders " + "WHERE id = @id", db);
        await joined.ExecuteNonQueryAsync();

        // Not keyed, so reported.
        await using var all = new NpgsqlCommand("DELETE FROM orders", db);
        await all.ExecuteNonQueryAsync();
        await using var quoted = new NpgsqlCommand("DELETE FROM orders WHERE title = '@id'", db);
        await quoted.ExecuteNonQueryAsync();
        await using var contains = new NpgsqlCommand("DELETE FROM orders WHERE tags @> @tags", db);
        await contains.ExecuteNonQueryAsync();
        await using var comment = new NpgsqlCommand("DELETE FROM orders WHERE title = @title -- @id", db);
        await comment.ExecuteNonQueryAsync();
        await using var lines = new NpgsqlCommand(@"
UPDATE orders
SET title = @title", db);
        await lines.ExecuteNonQueryAsync();
        await using var rawAll = new NpgsqlCommand("""
            UPDATE orders
            SET title = @title
            WHERE title = @other
            """, db);
        await rawAll.ExecuteNonQueryAsync();

        // Keyed, so clean.
        await using var reversed = new NpgsqlCommand("DELETE FROM orders WHERE @id = id", db);
        await reversed.ExecuteNonQueryAsync();
        await using var list = new NpgsqlCommand("DELETE FROM orders WHERE id IN (@id, @other)", db);
        await list.ExecuteNonQueryAsync();
        await using var same = new NpgsqlCommand("DELETE FROM orders WHERE id >= @id AND id <= @id", db);
        await same.ExecuteNonQueryAsync();
        await using var sameColon = new NpgsqlCommand("DELETE FROM orders WHERE id >= :id AND id <= :id", db);
        await sameColon.ExecuteNonQueryAsync();
        await using var third = new NpgsqlCommand(@"DELETE FROM orders
WHERE title = @title
  AND id = @id", db);
        await third.ExecuteNonQueryAsync();
        await using var letters = new NpgsqlCommand("DELETE FROM orders WHERE title = 'é' AND id = @id", db);
        await letters.ExecuteNonQueryAsync();
        await using var mixed = new NpgsqlCommand("DELETE FROM orders WHERE title = $1 AND id = @id", db);
        await mixed.ExecuteNonQueryAsync();
        await using var created = source.CreateCommand("DELETE FROM orders WHERE id = @id");
        await created.ExecuteNonQueryAsync();

        // Not keyed, or banned, so reported.
        await using var title = new NpgsqlCommand("DELETE FROM orders WHERE title = @title", db);
        await title.ExecuteNonQueryAsync();
        await using var open = new NpgsqlCommand("DELETE FROM orders WHERE id >= @a AND id <= @b", db);
        await open.ExecuteNonQueryAsync();
        await using var second = new NpgsqlCommand("""
            DELETE FROM orders WHERE id = @id;
            DELETE FROM orders WHERE title = @title
            """, db);
        await second.ExecuteNonQueryAsync();
        await using var skip = new NpgsqlCommand("SELECT id FROM orders ORDER BY id LIMIT 10 OFFSET @skip", db);
        await skip.ExecuteNonQueryAsync();
    }
}

using Npgsql;
using Courier;

var pool = NpgsqlDataSource.Create("Host=example.invalid;Database=orders");
await using var conn = await pool.OpenConnectionAsync();
await Courier.SendAsync();

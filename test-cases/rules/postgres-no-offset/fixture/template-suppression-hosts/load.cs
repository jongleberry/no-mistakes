using Npgsql;

class Orders {
    void Load(NpgsqlConnection conn) {
        new NpgsqlCommand("SELECT id FROM orders OFFSET 1 -- no-mistakes-disable-line postgres-no-offset", conn).ExecuteReader();
        // no-mistakes-disable-next-line postgres-no-offset
        new NpgsqlCommand("SELECT id FROM orders OFFSET 1", conn).ExecuteReader();
    }
}

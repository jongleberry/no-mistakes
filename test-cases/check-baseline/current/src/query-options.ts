declare const client: { query(sql: string, options?: { values: number[] }): void };

client.query("SELECT 'order'", {
  values: [1],
});
client.query('SELECT $1', { values: [1, ,] });
client.query(`SELECT \u0069d FROM refunds`);
client.query("SELECT  id FROM 'unclosed");

const sql = flag ? 'SELECT 1' : build();
client.query(sql);

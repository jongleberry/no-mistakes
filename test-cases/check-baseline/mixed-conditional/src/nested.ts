const sql = flag ? (other ? build() : 'SELECT 2') : 'SELECT 3';
client.query(sql);

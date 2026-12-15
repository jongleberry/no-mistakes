const known = 'SELECT 1';
const sql = flag ? known : 'SELECT 2';
client.query(sql);

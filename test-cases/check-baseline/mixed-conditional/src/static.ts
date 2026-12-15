const sql = flag ? 'SELECT 1' : 'SELECT 2';
client.query(sql);

const joined = flag ? 'SELECT 1' : 'SELECT ' + '2';
client.query(joined);

const both = flag ? 'SELECT ' + '3' : 'SELECT ' + '4';
client.query(both);

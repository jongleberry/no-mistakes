declare const supplied: string;
const sql = flag ? supplied : 'SELECT 2';
client.query(sql);

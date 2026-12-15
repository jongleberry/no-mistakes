// lock-reason: prevents: dup
// writer: worker
await query(`SELECT ${foo ? `a` : `b`} FROM t FOR UPDATE`);
const s = "// lock-reason: prevents: fake; writer: fake";
await query('SELECT 1 FOR UPDATE');

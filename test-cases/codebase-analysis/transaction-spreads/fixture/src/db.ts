export function withTx(pool, callback) { return callback(pool); }
export function begin(options, pool) { return pool.connect(); }

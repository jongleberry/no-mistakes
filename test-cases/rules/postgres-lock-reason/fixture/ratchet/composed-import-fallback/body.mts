const first = "\x53ELECT pg_advisory_lock(1); ";
const second = "\x53ELECT pg_advisory_lock(2);";
export const composed = `${first}${second}`;

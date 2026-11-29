const first = "SELECT pg_advisory_lock(1); ";
const second = "SELECT pg_advisory_lock(2);";
export const composed = `${first}${second}`;

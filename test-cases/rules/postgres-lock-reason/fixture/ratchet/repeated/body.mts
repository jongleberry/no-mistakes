export const lock = "SELECT id FROM jobs WHERE id = $1 FOR UPDATE";
export const helper = "SELECT reserveJob(1)";

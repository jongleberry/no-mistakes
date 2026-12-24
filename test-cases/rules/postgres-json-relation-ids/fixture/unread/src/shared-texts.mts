export const WRITE = "INSERT INTO jobs (payload) VALUES (jsonb_build_object('account_id', $1))";
export const READ = "SELECT id FROM jobs";

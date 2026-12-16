import { run } from "@example/db";

run("SELECT DISTINCT id AS job_id FROM jobs");
run("SELECT DISTINCT id job_id FROM jobs");
run('SELECT DISTINCT id AS "job_id" FROM jobs');
run("SELECT DISTINCT 'id' AS job_id FROM jobs");

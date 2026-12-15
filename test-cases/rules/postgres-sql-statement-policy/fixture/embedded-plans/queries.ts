import { run as execute } from "@example/db";
import { run } from "@other/db";

execute("select distinct id from jobs");
execute("SELECT DISTINCT owner FROM jobs");
execute("SELECT DISTINCT status FROM jobs");
execute("SELECT DISTINCT queue FROM jobs");
execute("SELECT id FROM jobs");
run("SELECT DISTINCT ignored FROM jobs");
execute(dynamicSql);

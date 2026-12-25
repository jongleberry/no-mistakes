import { exec } from "node:child_process";

exec("env -C $APP_DIR node moved.mjs");

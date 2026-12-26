import type { QueryExecutor as Run } from "@example/db";
type Options = { run: Run };
function proven({ run }: Options & { label: string }) { run("BEGIN"); }
function member(options: Options & { label: string }) { options.run("BEGIN"); }
function erased({ run }: Options & any) { run("BEGIN"); }
function ambiguous({ run }: Options & { run: any }) { run("BEGIN"); }
function uncertain({ run }: Options & unknown) { run("BEGIN"); }
function impossible({ run }: Options & never) { run("BEGIN"); }

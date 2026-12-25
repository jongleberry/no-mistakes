import { load } from "./load";
import { repeated, withConcurrency, type Task } from "./pool";

declare function makeTask(id: string): Task<unknown>;
declare function makeTasks(ids: string[]): Task<unknown>[];

let task: Task<unknown> = async () => 1;
let tasks: Task<unknown>[] = [];
export function replace(id: string) {
  task = () => load(id);
  tasks = [task];
}

/** One function first and a table of functions second: both answers are the same. */
export async function made(ids: string[]) {
  await repeated(makeTask("a"), 5); // advisory
  await withConcurrency(makeTasks(ids), 5); // advisory
  await withConcurrency(ids.map((id) => makeTask(id)), 5); // advisory
}

export async function spread(pair: [Task<unknown>, number], pool: [Task<unknown>[], number]) {
  await repeated(...pair); // advisory
  await withConcurrency(...pool); // advisory
}

export async function replaced() {
  await repeated(task, 5);
  await withConcurrency(tasks, 5);
}

export async function received(one: Task<unknown>, all: Task<unknown>[]) {
  await repeated(one, 5);
  await withConcurrency(all, 5);
}

export class Jobs {
  constructor(
    private one: Task<unknown>,
    private all: Task<unknown>[],
  ) {}

  async run() {
    await repeated(this.one, 5);
    await withConcurrency(this.all, 5);
  }
}

import { read } from "@data-stores/psql";

async function helper() {
  await read();
}

async function firstRoute() {
  await helper();
}

async function wrapper() {
  await helper();
}

export async function shortcut(first: boolean): Promise<void> {
  if (first) await helper();
  await wrapper();
  await shortcut(false);
}

export async function tie(first: boolean): Promise<void> {
  if (first) await firstRoute();
  await wrapper();
  await tie(false);
}

export async function parallel(first: boolean): Promise<void> {
  if (first) await helper();
  await helper();
  await parallel(false);
}

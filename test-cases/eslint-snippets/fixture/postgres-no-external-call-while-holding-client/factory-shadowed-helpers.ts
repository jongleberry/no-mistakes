import { beginTransaction } from "./db";

async function notify(url: string) {
  await fetch(url);
}

async function forward(url: string) {
  await notify(url);
}

export async function callsTopLevelHelpers(url: string) {
  await using tx = await beginTransaction();
  await notify(url);
  await forward(url);
  await tx.commit();
}

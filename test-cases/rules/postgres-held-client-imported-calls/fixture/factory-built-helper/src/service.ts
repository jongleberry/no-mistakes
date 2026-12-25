import { pool, readUsers } from "./db";
import { withDestructuredTx } from "./destructured-tx";
import { withBarrelTx } from "./barrel";
import {
  withBarrelTx as withOtherBarrelTx,
  withDestructuredTx as withOtherDestructuredTx,
} from "./other-tx";

export async function badDestructured() {
  await withDestructuredTx(pool, async () => {
    await readUsers();
  });
}

export async function badBarrel() {
  await withBarrelTx(pool, async () => {
    await readUsers();
  });
}

export async function quiet() {
  await withOtherDestructuredTx(pool, async () => {
    await readUsers();
  });
  await withOtherBarrelTx(pool, async () => {
    await readUsers();
  });
}

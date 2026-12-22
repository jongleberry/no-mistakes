import { beginTransaction } from "./db";

async function notify(url: string) {
  await fetch(url);
}

let mutableNotify = async (url: string) => {
  await fetch(url);
};
mutableNotify = async () => {};

async function wrapperShadow(url: string, notify: (u: string) => Promise<void>) {
  await notify(url);
}

export async function shadowedByParamClean(
  url: string,
  notify: (u: string) => Promise<void>,
) {
  await using tx = await beginTransaction();
  await notify(url);
  await wrapperShadow(url, notify);
  await mutableNotify(url);
  await tx.commit();
}

export async function shadowedByInnerClean(url: string) {
  const notify = async () => {};
  await using tx = await beginTransaction();
  await notify();
  await tx.commit();
  void url;
}

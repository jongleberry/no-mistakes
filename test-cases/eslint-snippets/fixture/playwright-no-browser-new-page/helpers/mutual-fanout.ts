import type { BrowserLike } from "./monitored-page";

export async function pairA(b: BrowserLike, depth: number): Promise<void> {
  if (depth <= 0) {
    const ctx = await b.newContext();
    await ctx.close();
    return;
  }
  await pairB(b, depth - 1);
  await pairB(b, depth - 1);
}

export async function pairB(b: BrowserLike, depth: number): Promise<void> {
  await pairA(b, depth);
  await pairA(b, depth);
}

export async function mutualFanout0(b: BrowserLike): Promise<void> {
  await m1(b);
  await m1(b);
}
async function m1(b: BrowserLike): Promise<void> {
  await m2(b);
  await m2(b);
}
async function m2(b: BrowserLike): Promise<void> {
  await m3(b);
  await m3(b);
}
async function m3(b: BrowserLike): Promise<void> {
  await m4(b);
  await m4(b);
}
async function m4(b: BrowserLike): Promise<void> {
  await m5(b);
  await m5(b);
}
async function m5(b: BrowserLike): Promise<void> {
  await m6(b);
  await m6(b);
}
async function m6(b: BrowserLike): Promise<void> {
  await m7(b);
  await m7(b);
}
async function m7(b: BrowserLike): Promise<void> {
  await m8(b);
  await m8(b);
}
async function m8(b: BrowserLike): Promise<void> {
  await mutualFanout0(b);
  await mutualFanout0(b);
}

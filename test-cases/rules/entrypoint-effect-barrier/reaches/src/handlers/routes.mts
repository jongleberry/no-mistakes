import { cached, cachedUser } from '@fixture/cache';
import { readUser } from '@fixture/db';
import { loadSharedUser } from '@fixture/loaders';

export async function directHandler() {
  return readUser('direct');
}

async function helperRead() {
  return readUser('helper');
}

export async function helperHandler() {
  return helperRead();
}

export async function secondHelperHandler() {
  return helperRead();
}

export async function inlineBarrierHandler() {
  return cached('inline', () => readUser('inline'));
}

const loadConstUser = () => readUser('const');

export async function constBarrierHandler() {
  return cached('const', loadConstUser);
}

export async function moduleBarrierHandler() {
  return cached('module', loadSharedUser);
}

export async function cachedGetterHandler() {
  return cachedUser('cached');
}

async function executeUngated(loader: () => Promise<unknown>) {
  return loader();
}

export async function ungatedCallbackHandler() {
  return executeUngated(() => readUser('ungated'));
}

export const arrowHandler = async () => readUser('arrow');

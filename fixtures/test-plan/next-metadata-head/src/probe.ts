import { serverApi } from './client';

export async function probeRobots() {
  return serverApi.head('/robots.txt');
}

export async function probeHealth() {
  return serverApi.head('/health');
}

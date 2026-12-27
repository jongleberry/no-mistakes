function makeClient() {
  return { call(request: string) { return request; } };
}
export const client = makeClient();
export const response = client.call('request');
export type Size = number;

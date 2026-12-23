import { THINGS_PATH } from "./paths";

let current = "/api/v1/things";
const paths = { things: "/api/v1/things" };

export async function fromParameter(path: string): Promise<string> {
  return serverApi.get(path);
}
export async function fromImport(): Promise<string> {
  return serverApi.get(THINGS_PATH);
}
export async function fromLet(): Promise<string> {
  return serverApi.get(current);
}
export async function fromMember(): Promise<string> {
  return serverApi.get(paths.things);
}
export async function fromCall(id: string): Promise<string> {
  return serverApi.get(buildPath(id));
}
export async function fromChoice(id: string): Promise<string> {
  return serverApi.get(id ? `/api/v1/things/${id}` : "/api/v1/things");
}
export async function fromPlaceholderOnly(path: string): Promise<string> {
  return serverApi.get(`${path}`);
}
export async function fromSum(base: string, path: string): Promise<string> {
  return serverApi.get(base + path);
}
export async function fromSpread(args: [string]): Promise<string> {
  return serverApi.get(...args);
}
export async function fromNothing(): Promise<string> {
  return serverApi.get();
}
export async function fromPlaceholderWithQuery(path: string): Promise<string> {
  return serverApi.get(`${path}?full=1`);
}
export async function fromTag(id: string): Promise<string> {
  return serverApi.get(url`/api/v1/things/${id}`);
}
export async function fromLogical(path?: string): Promise<string> {
  return serverApi.get(path ?? "/api/v1/things");
}
export async function fromAwait(): Promise<string> {
  return serverApi.get(await resolvePath());
}
export async function fromUrl(): Promise<string> {
  return serverApi.get(new URL("/api/v1/things", origin));
}
export async function fromNumber(): Promise<string> {
  return serverApi.get(1);
}
export async function fromConstBase(id: string): Promise<string> {
  return serverApi.get(`${BASE}/${id}`);
}
export async function fromCallBase(id: string): Promise<string> {
  return serverApi.get(thingsPath() + "/" + id);
}
export async function fromSlashAndPlaceholder(id: string): Promise<string> {
  return serverApi.get(`/${id}/`);
}

const BASE = "/api/v1/things";

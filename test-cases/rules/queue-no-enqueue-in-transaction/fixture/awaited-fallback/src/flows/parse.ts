import { enqueue, transaction } from "./services";

type Reviver = (key: string, value: unknown) => unknown;
export function parse(text: string, key: string, revivers: Record<string, Promise<Reviver | undefined>>) {
  return transaction("write", async () => {
    JSON.parse(text, (await revivers[key]) ?? ((_field, value) => {
      enqueue({ id: "draft" });
      return value;
    }));
  });
}

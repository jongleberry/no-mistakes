import { Button as ClientButton } from "./Button.client";

export function Button({ label }: { label: string }) {
  return <ClientButton label={label} />;
}

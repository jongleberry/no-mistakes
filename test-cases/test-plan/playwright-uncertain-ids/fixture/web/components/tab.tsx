import { TABS } from "./ids";

export function Tab({ tab }: { tab: keyof typeof TABS }) {
  const id = TABS[tab];
  return <div data-testid={id} />;
}

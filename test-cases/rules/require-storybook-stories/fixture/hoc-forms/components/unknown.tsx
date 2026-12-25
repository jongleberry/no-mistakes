import * as kit from "view-kit";
import { observer } from "view-store";
import { Label } from "./Icon";

const View = () => <p />;
class Store {}
const later = async (Inner: unknown) => {
  const Wrapped = () => <p>{String(Inner)}</p>;
  return Wrapped;
};
function* steps(Inner: unknown) {
  yield Inner;
}
const same = (Inner: unknown) => Inner;
const again = (Inner: unknown): unknown => again(Inner);
const pick = (Inner: unknown) => {
  if (Inner) {
    const found = () => <p />;
    return found;
  } else {
    const found = 1;
    return found;
  }
};

export const Member = kit.observe(View);
export const Imported = observer(Label);
export const Nested = observer(kit.observe(View));
export const Inline = observer(() => <p />);
export const Later = later(View);
export const Steps = steps(View);
export const Same = same(View);
export const Again = again(View);
export const Pick = pick(View);
export const Computed = kit.list[0](View);
export const Quiet = observer(new Store());

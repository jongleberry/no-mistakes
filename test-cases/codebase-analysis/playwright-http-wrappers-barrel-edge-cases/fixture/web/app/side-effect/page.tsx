import { localValue } from "../../http/side-effect-barrel";

export default async function SideEffectPage() {
  return <main>Side Effect {localValue}</main>;
}

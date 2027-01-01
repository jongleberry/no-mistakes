import { notFound as missing } from "next/navigation";
export const metadata = { title: "Lab ledger" };
export function Screen() {
  if (!visible) missing();
  return null;
}
export default () => null;

import { notFound as missing } from "next/navigation";
export const metadata = { [field]: "Lab ledger" };
export default function Screen() {
  if (!visible) missing();
  return null;
}

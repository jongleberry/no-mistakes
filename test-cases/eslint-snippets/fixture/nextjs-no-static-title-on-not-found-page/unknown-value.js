import { notFound as missing } from "next/navigation";
export const metadata = head;
export default function Screen() {
  if (!visible) missing();
  return null;
}

import { notFound as missing } from "next/navigation";
export const metadata = { robots: { index: false } };
export default function Screen() {
  if (!visible) missing();
  return null;
}

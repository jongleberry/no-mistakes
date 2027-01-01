import { notFound as missing } from "next/navigation";
export const metadata = { title: label };
export default function Screen() {
  if (!visible) missing();
  return null;
}

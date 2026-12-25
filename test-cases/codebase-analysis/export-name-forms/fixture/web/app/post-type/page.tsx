import type { Post } from "../../types/posts";

export default function Page() {
  const choice: Post["choice"] = "yes";
  return <section>{choice}</section>;
}

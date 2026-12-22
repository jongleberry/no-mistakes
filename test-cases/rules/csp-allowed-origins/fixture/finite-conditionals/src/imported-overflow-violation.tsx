import {
  DISALLOWED_PAIR,
  HOSTS_8_DISJOINT,
  HOSTS_9A,
  PATHS_8B,
  PATHS_9A,
} from "./overflow-hosts";
import { runtimeUrl } from "./runtime-imports";

declare const cond: boolean;
declare const c1: boolean;
declare const c2: boolean;
declare const s1: boolean;
declare const s2: boolean;
declare const s3: boolean;

const localHosts8 = s1
  ? s2
    ? s3
      ? "https://h10.example"
      : "https://h11.example"
    : s3
      ? "https://h12.example"
      : "https://h13.example"
  : s2
    ? s3
      ? "https://h14.example"
      : "https://h15.example"
    : s3
      ? "https://h16.example"
      : "https://h17.example";

export function OverflowViolations() {
  void fetch(cond ? HOSTS_9A : HOSTS_8_DISJOINT);
  void fetch(cond ? HOSTS_9A : localHosts8);
  void fetch(c1 ? runtimeUrl : c2 ? HOSTS_9A : HOSTS_8_DISJOINT);
  void fetch(`https://h1.example/${cond ? PATHS_9A : PATHS_8B}`);
  void new WebSocket(cond ? HOSTS_9A : HOSTS_8_DISJOINT);
  void fetch(cond ? DISALLOWED_PAIR : runtimeUrl);
  return <img src={cond ? HOSTS_9A : HOSTS_8_DISJOINT} alt="" />;
}

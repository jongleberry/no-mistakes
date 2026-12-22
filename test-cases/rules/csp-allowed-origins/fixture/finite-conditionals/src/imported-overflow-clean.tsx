import { HOSTS_8A, HOSTS_8B, HOSTS_9A, HOSTS_9B_OVERLAP } from "./overflow-hosts";

declare const cond: boolean;
declare const s1: boolean;
declare const s2: boolean;
declare const s3: boolean;

const localHosts8 = s1
  ? s2
    ? s3
      ? "https://h9.example"
      : "https://h10.example"
    : s3
      ? "https://h11.example"
      : "https://h12.example"
  : s2
    ? s3
      ? "https://h13.example"
      : "https://h14.example"
    : s3
      ? "https://h15.example"
      : "https://h16.example";

export function OverflowClean() {
  void fetch(cond ? HOSTS_8A : HOSTS_8B);
  void fetch(cond ? HOSTS_9A : HOSTS_9B_OVERLAP);
  void fetch(cond ? HOSTS_8A : localHosts8);
  return null;
}

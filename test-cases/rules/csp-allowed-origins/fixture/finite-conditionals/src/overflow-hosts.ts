declare const s1: boolean;
declare const s2: boolean;
declare const s3: boolean;
declare const s4: boolean;

export const HOSTS_8A = s1
  ? s2
    ? s3
      ? "https://h1.example"
      : "https://h2.example"
    : s3
      ? "https://h3.example"
      : "https://h4.example"
  : s2
    ? s3
      ? "https://h5.example"
      : "https://h6.example"
    : s3
      ? "https://h7.example"
      : "https://h8.example";

export const HOSTS_8B = s1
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

export const HOSTS_9A = s1 ? HOSTS_8A : "https://h9.example";

export const HOSTS_8_DISJOINT = s1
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

export const HOSTS_9B_OVERLAP = s1 ? HOSTS_8B : "https://h8.example";

export const PATHS_9A = s1
  ? s2
    ? s3
      ? "p1"
      : "p2"
    : s3
      ? "p3"
      : "p4"
  : s2
    ? s3
      ? "p5"
      : "p6"
    : s3
      ? "p7"
      : s4
        ? "p8"
        : "p9";

export const PATHS_8B = s1
  ? s2
    ? s3
      ? "p10"
      : "p11"
    : s3
      ? "p12"
      : "p13"
  : s2
    ? s3
      ? "p14"
      : "p15"
    : s3
      ? "p16"
      : "p17";

export const DISALLOWED_PAIR = s1 ? "https://h1.example" : "https://evil-pair.example";

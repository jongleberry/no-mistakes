import { BLOCK_IMG_POLICY } from "./imported-policies";

export const barePolicies = [
  "connect-src https://allowed.example",
  BLOCK_IMG_POLICY,
  `${BLOCK_IMG_POLICY}`,
  "" + BLOCK_IMG_POLICY,
];

"use client";

export function Pair() {
  fetch("/api/pair-one");
  fetch("/api/pair-two");
  return <div />;
}

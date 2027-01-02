"use client";

export function Button({ label }: { label: string }) {
  void fetch("/api/orders");
  return (
    <button data-testid="buy">
      {label}
    </button>
  );
}

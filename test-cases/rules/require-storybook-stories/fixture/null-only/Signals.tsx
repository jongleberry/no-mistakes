import { useEffect } from "react";

export function Beacon() {
  useEffect(() => {
    document.title = "Ready";
    return () => {};
  }, []);
  return null;
}

export const Silent = () => null;

export function Panel({ open }: { open: boolean }) {
  if (!open) return null;
  return <section />;
}

export const Marker = ({ active }: { active: boolean }) => {
  if (active) return <span />;
  return null;
};

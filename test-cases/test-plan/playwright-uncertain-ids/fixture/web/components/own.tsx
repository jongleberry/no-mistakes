// Each write is made from the name, so the first string may stay.
export function Own({ next }: { next?: string }) {
  let kept = "own-kept";
  kept = kept || next;
  let suffixed = "own-suffixed";
  suffixed = suffixed + next;
  return [<div data-testid={kept} />, <div data-testid={suffixed} />];
}

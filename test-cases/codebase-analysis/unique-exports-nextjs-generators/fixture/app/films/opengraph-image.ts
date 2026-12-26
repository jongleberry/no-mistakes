export function generateImageMetadata() {
  return [{ id: "small" }];
}
export default function image() {
  return new Response("image");
}

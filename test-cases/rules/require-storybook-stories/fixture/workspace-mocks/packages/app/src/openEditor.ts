export async function openEditor() {
  const { Editor } = await import("@acme/editor");
  return Editor;
}

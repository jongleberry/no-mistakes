const excluded = ["helper"];
function buildPreview(meta: string) {
  const excluded = ["Primary"];
  return { meta, excluded };
}
export default { title: "Shadow", excludeStories: excluded };
export const Primary = { args: { label: buildPreview("ok") } };
export const helper = 1;

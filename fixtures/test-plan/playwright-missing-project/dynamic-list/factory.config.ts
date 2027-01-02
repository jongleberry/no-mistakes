function rename(project: { name: string }, name: string) {
  return { ...project, name };
}
function makeProject() {
  const project = rename({ name: 'desktop' }, 'obsolete');
  return project;
}
export default { testDir: './spec', projects: [makeProject()] };

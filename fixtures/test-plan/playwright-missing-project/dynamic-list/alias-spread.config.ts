const project = { name: 'desktop' };
project.name = 'obsolete';
const alias = project;
export default { testDir: './spec', projects: [{ ...alias }] };

import { project } from './project';

export default { test: { projects: process.env.PARALLEL ? [project] : [] } };

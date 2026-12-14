import {
  makeMemberMutatedProject,
  makeMutatedProject,
  makeProject,
} from "./imported-shadowing-local-use-helper";

export default {
  projects: [makeProject(), makeMutatedProject(), makeMemberMutatedProject()],
};

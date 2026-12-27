export const flask_plain_middle = (u) => fetch(`/flask/plain/${u}/edit`);
export const flask_plain_last = (u) => fetch(`/flask/plain/${u}`);
export const flask_prefix_middle = (u) => fetch(`/flask/prefix/v-${u}/edit`);
export const flask_prefix_last = (u) => fetch(`/flask/prefix/v-${u}`);
export const flask_suffix_middle = (u) => fetch(`/flask/suffix/${u}.json/edit`);
export const flask_suffix_last = (u) => fetch(`/flask/suffix/${u}.json`);

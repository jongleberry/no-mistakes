export const flask_plain_middle = (u: string) => fetch(`/flask/plain/${u}/edit`);
export const flask_plain_last = (u: string) => fetch(`/flask/plain/${u}`);
export const flask_prefix_middle = (u: string) => fetch(`/flask/prefix/v-${u}/edit`);
export const flask_prefix_last = (u: string) => fetch(`/flask/prefix/v-${u}`);
export const flask_suffix_middle = (u: string) => fetch(`/flask/suffix/${u}.json/edit`);
export const flask_suffix_last = (u: string) => fetch(`/flask/suffix/${u}.json`);

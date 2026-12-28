export const django_plain_middle = (u: string) => fetch(`/django/plain/${u}/edit`);
export const django_plain_last = (u: string) => fetch(`/django/plain/${u}`);
export const django_prefix_middle = (u: string) => fetch(`/django/prefix/v-${u}/edit`);
export const django_prefix_last = (u: string) => fetch(`/django/prefix/v-${u}`);
export const django_suffix_middle = (u: string) => fetch(`/django/suffix/${u}.json/edit`);
export const django_suffix_last = (u: string) => fetch(`/django/suffix/${u}.json`);

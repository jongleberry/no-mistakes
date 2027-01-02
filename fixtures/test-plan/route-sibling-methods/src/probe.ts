declare const id: string;
fetch(`/review/${id}`, { method: "HEAD" });
fetch(`/guide/${id}`, { method: "HEAD" });
fetch(`/check/${id}`, { method: "HEAD" });

declare const dynMethod: string;
fetch("/users/me");
fetch("/users/42");
fetch("/users/a/b");
fetch("/users/42", { method: dynMethod });
fetch("/health", { method: "HEAD" });

locals {
  headers = {
    "Content-Security-Policy-Report-Only" = var.strict ? "default-src 'self'" : "default-src 'self'; img-src https://next.example.com"
    "Content-Security-Policy"             = var.enforced_policy
  }
}

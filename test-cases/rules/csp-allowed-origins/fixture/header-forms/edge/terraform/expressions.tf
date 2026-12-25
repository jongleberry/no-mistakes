locals {
  grouped = (join("; ", (["default-src 'self'", ("img-src https://cdn.example.com ${(var.origin)}")])))
  chosen  = "${var.strict ? "default-src 'none'; img-src https://cdn.example.com" : "default-src 'self'; img-src https://cdn.example.com"}"
  unknown = join("; ", local.directives)
  encoded = jsonencode({
    "Content-Security-Policy-Report-Only" = "default-src 'self'; img-src 'self'"
    "Content-Security-Policy"             = "default-src 'self'; img-src https://cdn.example.com"
  })
  for_each_path = [for path in var.paths : "default-src 'self'; img-src https://cdn.example.com"]
  looped        = "default-src 'self'; img-src https://cdn.example.com%{ for origin in var.origins } ${origin}%{ endfor }"
}

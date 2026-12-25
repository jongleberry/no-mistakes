locals {
  joined = join("; ", concat(
    ["default-src 'self'", "script-src 'sha256-RFWPLDbv2BY+rCkDzsE+0fr8ylGr2R2faWMhq4lfEQc='"],
    ["img-src https://cdn.example.com ${var.origins["cdn"]}"],
    var.strict ? ["connect-src 'self'"] : [],
  ))
  alone = "${join("; ", ["default-src 'self'", "img-src https://cdn.example.com"])}"
  heredoc = <<-EOT
    default-src 'self';
    connect-src ${var.env == "prod" ? "'self'" : "https://api.example.com"};
    img-src https://cdn.example.com %{ if var.env == "prod" }https://img.example.com%{ else }'self'%{ endif }
  EOT
  chosen = {
    prod = "default-src 'self'; img-src https://cdn.example.com ${lookup(var.origins, "img", "")}"
  }[var.env]
}

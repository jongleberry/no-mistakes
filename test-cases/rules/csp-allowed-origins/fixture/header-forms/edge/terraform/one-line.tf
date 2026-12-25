resource "aws_cloudfront_response_headers_policy" "site" {
  name = "site"
  custom_headers_config {
    items {
      header   = "Content-Security-Policy-Report-Only"
      override = true
      value    = "default-src 'self'; img-src https://next.example.com"
    }
    items {
      value  = "default-src 'self'; img-src https://next.example.com"
      header = "Content-Security-Policy-Report-Only"
    }
  }
  security_headers_config {
    content_security_policy {
      override                = true
      content_security_policy = <<-EOT
        default-src 'self';
        img-src https://cdn.example.com;
      EOT
    }
  }
}

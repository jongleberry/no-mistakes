export CONTENT_SECURITY_POLICY='default-src 'self'; script-src 'sha256-RFWPLDbv2BY+rCkDzsE+0fr8ylGr2R2faWMhq4lfEQc='; img-src https://cdn.example.com'
echo "add_header Content-Security-Policy-Report-Only \"default-src 'self'; img-src 'self'\";" > next.conf

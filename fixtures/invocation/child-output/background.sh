# The background process inherits the test socket but no output pipes.
sleep 6 </dev/null >/dev/null 2>&1 &
echo "$!" > "$1"

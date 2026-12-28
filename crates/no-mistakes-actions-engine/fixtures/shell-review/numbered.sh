echo 'echo x; affected --base A --head B' > run.sh
cat -n run.sh | bash
echo 'affected --base A --head B' > run.sh
cat -b run.sh | bash
printf '%s\n' 'echo x; affected --base A --head B' > another.sh
cat --number another.sh | bash
echo 'echo "x; affected --base A --head B"' > quoted.sh
cat --number-nonblank quoted.sh | bash
echo '# affected --base A --head B' > comment.sh
cat -b comment.sh | bash
echo 'echo x; affected "' > incomplete.sh
cat -n incomplete.sh | bash
printf '%b' 'affected --head B' > formatted.sh
cat -n formatted.sh | bash
echo 'affected --base A --head B' > mixed.sh
cat mixed.sh | bash
cat -n mixed.sh | bash

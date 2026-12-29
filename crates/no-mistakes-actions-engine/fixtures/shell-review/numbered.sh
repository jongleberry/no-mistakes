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
echo 'echo $(affected --base A --head B)' > dollar.sh
cat -n dollar.sh | bash
echo 'echo `affected --base A --head B`' > ticks.sh
cat -b ticks.sh | bash
echo 'echo <(affected --base A --head B)' > process.sh
cat --number process.sh | bash
X='x;'
echo "echo $X affected --base A --head B" > dynamic.sh
cat --number-nonblank dynamic.sh | bash
printf '%s\n' "echo $X affected --base A --head B" > arg.sh
cat -n arg.sh | bash
printf "echo $X affected --base A --head B\n" > format.sh
cat -n format.sh | bash
echo -n 'echo x; ' > append.sh
echo 'affected --base A --head B' >> append.sh
cat -n append.sh | bash
printf '%s' 'echo x; ' > joined.sh
echo 'affected --base A --head B' >> joined.sh
cat -b joined.sh | bash
echo -n 'echo x; ' > first-n.sh
echo 'affected --base A --head B' > second-n.sh
cat -n first-n.sh second-n.sh | bash
echo -n 'echo x; ' > first-b.sh
echo 'affected --base A --head B' > second-b.sh
cat -b first-b.sh second-b.sh | bash
echo -n 'echo x; ' > first-number.sh
echo 'affected --base A --head B' > second-number.sh
cat --number first-number.sh second-number.sh | bash
echo -n 'echo x; ' > first-number-nonblank.sh
echo 'affected --base A --head B' > second-number-nonblank.sh
cat --number-nonblank first-number-nonblank.sh second-number-nonblank.sh | bash

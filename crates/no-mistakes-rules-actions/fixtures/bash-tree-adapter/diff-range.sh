cat <(git diff "${{ github.event.pull_request.base.sha }}" "${{ github.event.pull_request.head.sha }}")
echo '$(git diff ${{ github.event.pull_request.base.sha }} ${{ github.event.pull_request.head.sha }})'

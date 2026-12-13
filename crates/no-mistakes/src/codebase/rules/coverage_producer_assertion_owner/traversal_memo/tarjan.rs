pub(super) fn tarjan_scc(adj: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let n = adj.len();
    let (mut counter, mut index, mut lowlink) = (0usize, vec![usize::MAX; n], vec![0usize; n]);
    let (mut on_stack, mut tarjan_stack, mut call_stack, mut components) =
        (vec![false; n], Vec::new(), Vec::<(usize, usize)>::new(), Vec::new());
    for start in 0..n {
        if index[start] != usize::MAX {
            continue;
        }
        push(start, &mut counter, &mut index, &mut lowlink, &mut on_stack, &mut tarjan_stack, &mut call_stack);
        while let Some((node, edge_idx)) = call_stack.last_mut() {
            let v = *node;
            if *edge_idx < adj[v].len() {
                let w = adj[v][*edge_idx];
                *edge_idx += 1;
                if index[w] == usize::MAX {
                    push(w, &mut counter, &mut index, &mut lowlink, &mut on_stack, &mut tarjan_stack, &mut call_stack);
                } else if on_stack[w] {
                    lowlink[v] = lowlink[v].min(index[w]);
                }
            } else {
                call_stack.pop();
                if lowlink[v] == index[v] {
                    components.push(pop(v, &mut on_stack, &mut tarjan_stack));
                }
                if let Some(&(parent, _)) = call_stack.last() {
                    lowlink[parent] = lowlink[parent].min(lowlink[v]);
                }
            }
        }
    }
    components
}

fn push(
    v: usize,
    counter: &mut usize,
    index: &mut [usize],
    lowlink: &mut [usize],
    on_stack: &mut [bool],
    tarjan_stack: &mut Vec<usize>,
    call_stack: &mut Vec<(usize, usize)>,
) {
    index[v] = *counter;
    lowlink[v] = *counter;
    *counter += 1;
    on_stack[v] = true;
    tarjan_stack.push(v);
    call_stack.push((v, 0));
}

fn pop(v: usize, on_stack: &mut [bool], tarjan_stack: &mut Vec<usize>) -> Vec<usize> {
    let mut comp = Vec::new();
    loop {
        let w = tarjan_stack.pop().expect("node on tarjan stack");
        on_stack[w] = false;
        comp.push(w);
        if w == v {
            return comp;
        }
    }
}

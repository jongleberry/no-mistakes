use super::EdgeNeighbors;

pub struct EdgeNeighborsIter<'a, Node, Kind> {
    view: EdgeNeighbors<'a, Node, Kind>,
    front: usize,
    back: usize,
}

impl<'a, Node, Kind> EdgeNeighborsIter<'a, Node, Kind> {
    pub(super) fn new(view: EdgeNeighbors<'a, Node, Kind>) -> Self {
        let back = view.len();
        Self {
            view,
            front: 0,
            back,
        }
    }
}

impl<Node, Kind> Clone for EdgeNeighborsIter<'_, Node, Kind> {
    fn clone(&self) -> Self {
        Self {
            view: self.view,
            front: self.front,
            back: self.back,
        }
    }
}

impl<'a, Node, Kind> Iterator for EdgeNeighborsIter<'a, Node, Kind> {
    type Item = (&'a Node, &'a Kind);

    fn next(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        let item = self.view.get(self.front);
        self.front += 1;
        item
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.back.saturating_sub(self.front);
        (len, Some(len))
    }
}

impl<Node, Kind> DoubleEndedIterator for EdgeNeighborsIter<'_, Node, Kind> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        self.back -= 1;
        self.view.get(self.back)
    }
}

impl<Node, Kind> ExactSizeIterator for EdgeNeighborsIter<'_, Node, Kind> {}

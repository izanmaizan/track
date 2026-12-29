use std::sync::Arc;

use crate::{Bounds, Item, Point};

type Items = Vec<Arc<Item>>;

const MAX_UNDO: usize = 200;

#[derive(Default)]
pub struct Document {
    items: Items,
    undo: Vec<Items>,
    redo: Vec<Items>,
    gesture: Option<Items>,
}

impl From<Vec<Item>> for Document {
    fn from(items: Vec<Item>) -> Self {
        Self { items: items.into_iter().map(Arc::new).collect(), ..Self::default() }
    }
}

impl Document {
    pub fn items(&self) -> &[Arc<Item>] {
        &self.items
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn bounds(&self) -> Option<Bounds> {
        self.items.iter().map(|i| i.bounds()).reduce(Bounds::union)
    }

    pub fn begin(&mut self) {
        self.commit();
        self.gesture = Some(self.items.clone());
    }

    pub fn commit(&mut self) -> bool {
        let Some(before) = self.gesture.take() else { return false };
        let same = before.len() == self.items.len()
            && before.iter().zip(&self.items).all(|(a, b)| Arc::ptr_eq(a, b));
        if !same {
            self.redo.clear();
            self.undo.push(before);
            if self.undo.len() > MAX_UNDO {
                self.undo.remove(0);
            }
        }
        !same
    }

    pub fn cancel(&mut self) {
        if let Some(before) = self.gesture.take() {
            self.items = before;
        }
    }

    pub fn add(&mut self, item: Item) {
        self.add_all([item]);
    }

    pub fn add_all(&mut self, items: impl IntoIterator<Item = Item>) {
        self.exchange(&[], items);
    }

    pub fn exchange(&mut self, old: &[Arc<Item>], items: impl IntoIterator<Item = Item>) {
        self.begin();
        self.items.retain(|item| !old.iter().any(|o| Arc::ptr_eq(o, item)));
        self.items.extend(items.into_iter().map(Arc::new));
        self.commit();
    }

    pub fn clear(&mut self) {
        self.begin();
        self.items.clear();
        self.commit();
    }

    pub fn remove(&mut self, index: usize) {
        self.begin();
        if index < self.items.len() {
            self.items.remove(index);
        }
        self.commit();
    }

    pub fn erase_at(&mut self, p: Point, radius: f32) {
        self.items.retain(|i| !i.hit(p, radius));
    }

    pub fn replace(&mut self, index: usize, item: Item) {
        if let Some(slot) = self.items.get_mut(index) {
            *slot = Arc::new(item);
        }
    }

    pub fn hit(&self, p: Point, radius: f32) -> Option<usize> {
        self.items.iter().rposition(|i| i.hit(p, radius))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        self.cancel();
        if let Some(items) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.items, items));
        }
    }

    pub fn redo(&mut self) {
        self.cancel();
        if let Some(items) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.items, items));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, Shape};

    fn line(y: f32) -> Item {
        Item {
            kind: Kind::Shape {
                shape: Shape::Line,
                from: Point::new(0.0, y),
                to: Point::new(100.0, y),
            },
            color: [0, 0, 0, 255],
            width: 2.0,
        }
    }

    #[test]
    fn one_undo_brings_back_what_was_exchanged() {
        let mut doc = Document::from(vec![line(0.0), line(50.0)]);
        let sketch = doc.items()[0].clone();
        doc.exchange(&[sketch], [line(70.0), line(80.0)]);
        assert_eq!(doc.items().len(), 3);
        assert_eq!(*doc.items()[0], line(50.0));
        doc.undo();
        assert_eq!(*doc.items()[0], line(0.0));
        assert_eq!(doc.items().len(), 2);
    }

    #[test]
    fn undo_and_redo_cover_add_erase_and_clear() {
        let mut doc = Document::default();
        doc.add(line(0.0));
        doc.add(line(50.0));
        doc.begin();
        doc.erase_at(Point::new(10.0, 0.0), 3.0);
        doc.erase_at(Point::new(10.0, 50.0), 3.0);
        assert!(doc.commit());
        assert!(doc.is_empty());
        doc.undo();
        assert_eq!(doc.items().len(), 2);
        doc.add_all([line(70.0), line(80.0)]);
        doc.undo();
        assert_eq!(doc.items().len(), 2, "items added together are undone together");
        doc.clear();
        doc.undo();
        doc.undo();
        assert_eq!(doc.items().len(), 1);
        doc.redo();
        assert_eq!(doc.items().len(), 2);
        doc.undo();
        doc.add(line(9.0));
        assert!(!doc.can_redo(), "a new edit drops the redo branch");
    }

    #[test]
    fn edits_that_change_nothing_leave_no_history() {
        let mut doc = Document::default();
        doc.clear();
        doc.begin();
        doc.erase_at(Point::default(), 5.0);
        assert!(!doc.commit());
        assert!(!doc.can_undo());
        doc.add(line(0.0));
        doc.begin();
        doc.erase_at(Point::default(), 5.0);
        doc.cancel();
        assert_eq!(doc.items().len(), 1);
    }
}

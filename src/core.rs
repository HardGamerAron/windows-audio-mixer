//! Körkörös (ring) buffer minták átadásához.

/// Fix kapacitású ring buffer. Teli állapotban az írás csak annyit ír, amennyi elfér.
#[derive(Debug)]
pub struct Buffer<T: Default + Clone> {
    data: Vec<T>,
    read: usize,
    len: usize,
}

impl<T: Default + Clone> Buffer<T> {
    pub fn new(capacity: usize) -> Self {
        Self { data: vec![T::default(); capacity.max(1)], read: 0, len: 0 }
    }
    pub fn capacity(&self) -> usize { self.data.len() }
    /// Olvasásra váró elemek száma.
    pub fn available(&self) -> usize { self.len }
    /// Szabad hely.
    pub fn free(&self) -> usize { self.data.len() - self.len }

    /// Nem blokkoló írás, visszaadja a ténylegesen beírt elemek számát.
    pub fn write_nonblocking(&mut self, samples: &[T]) -> usize {
        let n = samples.len().min(self.free());
        let cap = self.data.len();
        for (i, s) in samples.iter().take(n).enumerate() {
            let idx = (self.read + self.len + i) % cap;
            self.data[idx] = s.clone();
        }
        self.len += n;
        n
    }

    /// Nem blokkoló olvasás, legfeljebb `max_out` elem.
    pub fn read_nonblocking(&mut self, max_out: usize) -> Vec<T> {
        let n = max_out.min(self.len);
        let cap = self.data.len();
        let out: Vec<T> = (0..n).map(|i| self.data[(self.read + i) % cap].clone()).collect();
        self.read = (self.read + n) % cap;
        self.len -= n;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_then_read_all() {
        let mut b = Buffer::new(100);
        let data: Vec<f32> = (0..100).map(|i| i as f32).collect();
        assert_eq!(b.write_nonblocking(&data), 100);
        assert_eq!(b.available(), 100);
        assert_eq!(b.read_nonblocking(100), data);
        assert_eq!(b.available(), 0);
    }

    #[test]
    fn full_buffer_accepts_only_free_space() {
        let mut b = Buffer::new(10);
        assert_eq!(b.write_nonblocking(&[1.0f32; 20]), 10);
        assert_eq!(b.write_nonblocking(&[1.0f32; 5]), 0);
    }

    #[test]
    fn wraps_around_in_order() {
        let mut b = Buffer::new(4);
        b.write_nonblocking(&[1, 2, 3]);
        assert_eq!(b.read_nonblocking(2), vec![1, 2]);
        b.write_nonblocking(&[4, 5, 6]);
        assert_eq!(b.read_nonblocking(10), vec![3, 4, 5, 6]);
    }

    #[test]
    fn partial_read_updates_available() {
        let mut b = Buffer::new(100);
        assert_eq!(b.write_nonblocking(&[1.0f32, 2.0, 3.0]), 3);
        assert_eq!(b.read_nonblocking(2).len(), 2);
        assert_eq!(b.available(), 1);
    }
}

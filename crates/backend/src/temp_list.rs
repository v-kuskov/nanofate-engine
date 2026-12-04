use std::cell::{Cell, UnsafeCell};
use std::mem::MaybeUninit;

use arrayvec::ArrayVec;

const CHUNK: usize = 32;

struct Chunk<T>([UnsafeCell<MaybeUninit<T>>; CHUNK]);

pub(crate) struct TempArray<T, const N: usize> {
    items: UnsafeCell<ArrayVec<T, N>>,
}

impl<T, const N: usize> TempArray<T, N> {
    pub(crate) fn new() -> Self {
        Self {
            items: UnsafeCell::new(ArrayVec::new()),
        }
    }

    pub(crate) fn add(&self, item: T) -> &T {
        let items = unsafe { &mut *self.items.get() };
        items.push(item);
        &items[items.len() - 1]
    }
}

pub(crate) struct TempList<T> {
    chunks: UnsafeCell<Vec<Box<Chunk<T>>>>,
    len: Cell<usize>,
}

impl<T> Default for TempList<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> TempList<T> {
    pub(crate) fn new() -> Self {
        Self {
            chunks: UnsafeCell::new(Vec::new()),
            len: Cell::new(0),
        }
    }

    pub(crate) fn add(&self, item: T) -> &T {
        let index = self.len.get();
        self.len.set(index + 1);
        let chunks = unsafe { &mut *self.chunks.get() };
        if index / CHUNK == chunks.len() {
            chunks.push(Box::new(Chunk(std::array::from_fn(|_| {
                UnsafeCell::new(MaybeUninit::uninit())
            }))));
        }
        let cell = &chunks[index / CHUNK].0[index % CHUNK];
        unsafe {
            (*cell.get()).write(item);
            (*cell.get()).assume_init_ref()
        }
    }
}

impl<T> Drop for TempList<T> {
    fn drop(&mut self) {
        let chunks = self.chunks.get_mut();
        for index in 0..self.len.get() {
            unsafe {
                (*chunks[index / CHUNK].0[index % CHUNK].get()).assume_init_drop();
            }
        }
    }
}

#[test]
fn test_add() {
    let list = TempList::new();
    let mut refs: Vec<&u32> = Vec::new();
    const ITEM_COUNT: u32 = 1024;

    for i in 0..ITEM_COUNT {
        refs.push(list.add(i))
    }

    for i in 0..ITEM_COUNT {
        assert_eq!(i, *refs[i as usize]);
    }
}

#[test]
fn test_array_add() {
    const ITEM_COUNT: u32 = 16;
    let list = TempArray::<u32, 16>::new();
    let mut refs: Vec<&u32> = Vec::new();

    for i in 0..ITEM_COUNT {
        refs.push(list.add(i))
    }

    for i in 0..ITEM_COUNT {
        assert_eq!(i, *refs[i as usize]);
    }
}

#[test]
#[should_panic]
fn test_array_overflow() {
    let list = TempArray::<u32, 1>::new();
    list.add(0);
    list.add(1);
}

#[test]
fn test_array_drop() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static DROPS: AtomicUsize = AtomicUsize::new(0);

    struct Bomb;
    impl Drop for Bomb {
        fn drop(&mut self) {
            DROPS.fetch_add(1, Ordering::SeqCst);
        }
    }

    {
        let list = TempArray::<Bomb, 8>::new();
        for _ in 0..5 {
            list.add(Bomb);
        }
        assert_eq!(DROPS.load(Ordering::SeqCst), 0);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 5);
}

#[test]
fn test_drop() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static DROPS: AtomicUsize = AtomicUsize::new(0);

    struct Bomb;
    impl Drop for Bomb {
        fn drop(&mut self) {
            DROPS.fetch_add(1, Ordering::SeqCst);
        }
    }

    {
        let list = TempList::new();
        for _ in 0..100 {
            list.add(Bomb);
        }
        assert_eq!(DROPS.load(Ordering::SeqCst), 0);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 100);
}

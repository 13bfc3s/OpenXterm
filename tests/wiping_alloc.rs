//! Freed memory holds nothing of what was in it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::RefCell;

use openxterm::wiping_alloc::{Wiping, LARGEST_WIPED};

thread_local! {
    /// Of each block the allocator got back: its size, and whether it was all
    /// zeros.
    static FREED: RefCell<Vec<(usize, bool)>> = const { RefCell::new(Vec::new()) };
}

/// The system's allocator, with a look at every block that is given back.
struct Looking;

unsafe impl GlobalAlloc for Looking {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        let bytes = unsafe { std::slice::from_raw_parts(block, layout.size()) };
        let blank = bytes.iter().all(|byte| *byte == 0);
        FREED.with_borrow_mut(|freed| freed.push((layout.size(), blank)));
        unsafe { System.dealloc(block, layout) }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        unsafe { System.realloc(block, layout, new_size) }
    }
}

/// A block of `size` bytes, each of them `x`.
fn filled(size: usize) -> (*mut u8, Layout) {
    let layout = Layout::from_size_align(size, 1).unwrap();
    let block = unsafe { Wiping(Looking).alloc(layout) };
    assert!(!block.is_null());
    unsafe { block.write_bytes(b'x', size) };
    (block, layout)
}

#[test]
fn a_block_is_blank_when_it_is_given_back() {
    for size in [1, 24, 4096, LARGEST_WIPED] {
        let (block, layout) = filled(size);
        unsafe { Wiping(Looking).dealloc(block, layout) };
        assert_eq!(FREED.take(), [(size, true)]);
    }
}

#[test]
fn growing_keeps_the_contents_and_leaves_no_copy() {
    for new_size in [7, 24, 100, LARGEST_WIPED * 2] {
        let (block, layout) = filled(24);
        let moved = unsafe { Wiping(Looking).realloc(block, layout, new_size) };
        assert_eq!(FREED.take(), [(24, true)]);
        let kept = unsafe { std::slice::from_raw_parts(moved, new_size.min(24)) };
        assert!(kept.iter().all(|byte| *byte == b'x'));
        let layout = Layout::from_size_align(new_size, 1).unwrap();
        unsafe { Wiping(Looking).dealloc(moved, layout) };
        FREED.take();
    }
}

/// Pictures and scrollback: too large to hold a password, and too slow to wipe.
#[test]
fn a_large_block_is_left_as_it_is() {
    let (block, layout) = filled(LARGEST_WIPED + 1);
    unsafe { Wiping(Looking).dealloc(block, layout) };
    assert_eq!(FREED.take(), [(LARGEST_WIPED + 1, false)]);
}

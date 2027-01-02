//! An allocator that overwrites memory before giving it back.
//!
//! A password passes through code that is not ours: egui's input events, the
//! clipboard, the keyring's D-Bus messages, the FTP client's commands. Each
//! keeps a copy for a moment and frees it without wiping it, and freed memory
//! stays readable, in a core dump for one, until something else is written
//! there. Wiping every small block as it is freed covers all of those copies.
//!
//! What OpenXterm holds itself is wiped by its own types, whichever allocator
//! is in use: [`crate::credentials::CredentialSecret`] and
//! [`crate::secret_entry::SecretEntry`].

use std::alloc::{GlobalAlloc, Layout};

/// The largest block that is wiped. A password is in none that is larger:
/// those are pictures, drawn frames and scrollback, and wiping them would be
/// felt in every frame.
pub const LARGEST_WIPED: usize = 64 * 1024;

/// `A`, with every block of up to [`LARGEST_WIPED`] bytes wiped when it is
/// freed or moved.
pub struct Wiping<A>(pub A);

/// # Safety
///
/// `block` must be valid for writes of `size` bytes.
unsafe fn wipe(block: *mut u8, size: usize) {
    // SAFETY: the caller's promise.
    unsafe { block.write_bytes(0, size) };
    // The compiler knows that nothing reads a block after it is freed, and
    // would leave the line above out. It cannot know that this reads nothing.
    // SAFETY: no instructions, so nothing is read, written or clobbered.
    unsafe { std::arch::asm!("/* {0} */", in(reg) block, options(nostack, preserves_flags)) };
}

// SAFETY: every block comes from `A` and goes back to it with the layout it was
// made with, and is not touched after that.
unsafe impl<A: GlobalAlloc> GlobalAlloc for Wiping<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { self.0.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        unsafe { self.0.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        if layout.size() <= LARGEST_WIPED {
            unsafe { wipe(block, layout.size()) };
        }
        unsafe { self.0.dealloc(block, layout) }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if layout.size() > LARGEST_WIPED {
            return unsafe { self.0.realloc(block, layout, new_size) };
        }
        // `A` may move the block, and would leave the old one as it is.
        // SAFETY: `new_size` is not zero and does not overflow, as the caller
        // of `realloc` promises, and the alignment is a valid one.
        unsafe {
            let moved = self
                .0
                .alloc(Layout::from_size_align_unchecked(new_size, layout.align()));
            if !moved.is_null() {
                moved.copy_from_nonoverlapping(block, layout.size().min(new_size));
                self.dealloc(block, layout);
            }
            moved
        }
    }
}

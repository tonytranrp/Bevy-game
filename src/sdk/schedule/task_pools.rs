//! Task pool setup that has to happen before `DefaultPlugins` is added.

use bevy::tasks::{IoTaskPool, TaskPoolBuilder, available_parallelism};

/// Stack size of each IO task pool thread: 8 MiB.
///
/// Asset loading runs on the IO pool. With the default 2 MiB stack, loading the
/// character glTFs and textures at boot overflowed the stack in 3 of 6 runs
/// (Windows, 2026-12-02); with 8 MiB it never did.
const IO_THREAD_STACK_BYTES: usize = 8 * 1024 * 1024;

/// Creates Bevy's IO task pool with a larger thread stack.
///
/// Call it before `DefaultPlugins`: `TaskPoolPlugin` creates its pools with
/// `get_or_init`, so it keeps this one. The thread count matches Bevy's default
/// IO policy (25 % of the cores, at least 1, at most 4).
pub fn init_io_task_pool() {
    let threads = available_parallelism().saturating_add(2) / 4;
    IoTaskPool::get_or_init(|| {
        TaskPoolBuilder::default()
            .num_threads(threads.clamp(1, 4))
            .thread_name("IO Task Pool".to_string())
            .stack_size(IO_THREAD_STACK_BYTES)
            .build()
    });
}

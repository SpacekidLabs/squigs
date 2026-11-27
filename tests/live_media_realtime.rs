use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counted;
thread_local! {
    static TRACK: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
    static FREES: Cell<usize> = const { Cell::new(0) };
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if TRACK.try_with(Cell::get).unwrap_or(false) {
            ALLOCS.with(|n| n.set(n.get() + 1));
        }
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if TRACK.try_with(Cell::get).unwrap_or(false) {
            FREES.with(|n| n.set(n.get() + 1));
        }
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;

#[test]
fn live_feedback_playback_and_restart_neither_allocate_nor_free() {
    let mut project = exaclibre::live_media::demo_project();
    for label in [
        "DELAY",
        "COMB",
        "MODAL",
        "PHASER",
        "FLANGER",
        "CHORUS",
        "REVERB",
        "PIANO ROLL\nNOTE 0 4 C4 1\nNOTE 0 4 E4 1\nNOTE 0 4 G4 1",
    ] {
        project.add(
            exaclibre::model::Drawing::Rectangle {
                position: [0.0; 2],
                size: [100.0; 2],
                text: label.into(),
            },
            exaclibre::model::INK,
        );
    }
    let graph = exaclibre::graph::Graph::from_project(&project);
    let mut engine = exaclibre::audio::Engine::new(&graph, 44100.0);
    ALLOCS.with(|n| n.set(0));
    FREES.with(|n| n.set(0));
    TRACK.with(|v| v.set(true));
    for _ in 0..44100 {
        engine.sample(true, false);
    }
    engine.restart();
    for _ in 0..44100 {
        engine.sample(true, false);
    }
    TRACK.with(|v| v.set(false));
    assert_eq!(ALLOCS.with(Cell::get), 0, "allocations on audio path");
    assert_eq!(FREES.with(Cell::get), 0, "deallocations on audio path");
}

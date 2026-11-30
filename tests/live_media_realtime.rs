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
    let mut project = squigs::live_media::demo_project();
    for label in squigs::catalog::MODULES
        .iter()
        .map(|entry| entry.example)
        .filter(|example| *example != "OUT")
        .chain(["PIANO ROLL\nNOTE 0 4 C4 1\nNOTE 0 4 E4 1\nNOTE 0 4 G4 1"])
    {
        project.add(
            squigs::model::Drawing::Rectangle {
                position: [0.0; 2],
                size: [100.0; 2],
                text: label.into(),
            },
            squigs::model::INK,
        );
    }
    for role in squigs::lines::Role::CHOICES {
        let line = project.add(
            squigs::model::Drawing::Freehand {
                points: vec![[0.0, 50.0], [80.0, 0.0], [200.0, 90.0]],
            },
            squigs::model::INK,
        );
        project.element_mut(line).unwrap().line = Some(squigs::lines::Line {
            role,
            chosen: None,
            text: role.code().into(),
        });
    }
    let graph = squigs::graph::Graph::from_project(&project);
    let mut engine = squigs::audio::Engine::new(&graph, 44100.0);
    engine.metering = true;
    engine.watching = true;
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

#[test]
fn poly_voices_start_steal_and_sleep_without_allocating() {
    let mut project = squigs::boards::poly_keyboard();
    let frame = project.elements.iter_mut().find(|e| e.group.is_some());
    frame.unwrap().group.as_mut().unwrap().voices = 3;
    let graph = squigs::graph::Graph::from_project(&project);
    assert_eq!(graph.copies.len(), 3);
    let keyboard = graph
        .nodes
        .iter()
        .find(|n| n.module.kind == squigs::parser::Kind::Keyboard)
        .unwrap()
        .id;
    let mut engine = squigs::audio::Engine::new(&graph, 44100.0);
    let mut next = squigs::audio::Engine::new(&graph, 44100.0);
    let monitors = [
        engine.monitor(keyboard).unwrap(),
        next.monitor(keyboard).unwrap(),
    ];
    ALLOCS.with(|n| n.set(0));
    FREES.with(|n| n.set(0));
    TRACK.with(|v| v.set(true));
    let mut most = 0;
    for step in 0..40u8 {
        let notes = [40 + step, 45 + step % 7, 52, 60 + step % 5];
        let held = &notes[..step as usize % 5];
        for monitor in &monitors {
            monitor.hold(held.iter().map(|n| (*n, 0.8)));
        }
        if step == 20 {
            next.inherit(&mut engine);
            std::mem::swap(&mut next, &mut engine);
        }
        for _ in 0..4410 {
            engine.sample(true, false);
        }
        most = most.max(engine.copies_awake());
    }
    engine.restart();
    engine.sample(true, false);
    TRACK.with(|v| v.set(false));
    assert_eq!(most, 3);
    assert_eq!(ALLOCS.with(Cell::get), 0, "allocations on audio path");
    assert_eq!(FREES.with(Cell::get), 0, "deallocations on audio path");
}

#[test]
fn stereo_boxes_play_swap_and_restart_without_allocating() {
    use squigs::recipes::{assemble, audio};
    let labels: Vec<&str> = ["OSC", "PAN\nPAN 0.3"]
        .into_iter()
        .chain(
            squigs::catalog::MODULES
                .iter()
                .map(|entry| entry.example)
                .filter(|e| squigs::stereo::processes(squigs::parser::parse(e).unwrap().kind)),
        )
        .chain(["OUT"])
        .collect();
    let blocks: Vec<_> = labels.iter().map(|l| (*l, 0.0, 0.0)).collect();
    let wires: Vec<_> = (1..labels.len()).map(|i| audio(i - 1, i)).collect();
    let project = assemble(&blocks, &wires);
    let graph = squigs::graph::Graph::from_project(&project);
    assert!(graph.nodes.iter().filter(|n| n.stereo).count() > 25);
    let mut engine = squigs::audio::Engine::new(&graph, 44100.0);
    let mut next = squigs::audio::Engine::new(&graph, 44100.0);
    ALLOCS.with(|n| n.set(0));
    FREES.with(|n| n.set(0));
    TRACK.with(|v| v.set(true));
    for _ in 0..22050 {
        engine.sample(true, false);
    }
    next.inherit(&mut engine);
    for _ in 0..22050 {
        next.sample(true, false);
    }
    next.restart();
    next.sample(true, false);
    TRACK.with(|v| v.set(false));
    assert_eq!(ALLOCS.with(Cell::get), 0, "allocations on audio path");
    assert_eq!(FREES.with(Cell::get), 0, "deallocations on audio path");
}

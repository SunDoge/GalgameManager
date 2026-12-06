use super::*;
use plico_desktop::{CaptureOptions, CaptureSession, Source};
use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, Point, UiEvent, WheelDeltaMode, WheelEvent,
};

#[test]
#[ignore = "GPU profile of library scrolling"]
fn profile_library_scroll() {
    use std::time::Duration;

    let covers: Vec<_> = (0..8)
        .map(|index| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("assets/demo/cover-{index}.jpg"));
            Cover::find(&[path]).unwrap()
        })
        .collect();
    let mut catalog = sample_catalog();
    catalog.games = (0..512)
        .map(|id| Game {
            id,
            name: format!("Fixture {id:04}"),
            cover: Some(covers[id as usize % covers.len()].clone()),
            ..Game::default()
        })
        .collect();
    let mut view = Manager::new(catalog, None);
    let (loaded, ready) = std::sync::mpsc::channel();
    view.cover_cache.start(std::sync::Arc::new(move || {
        let _ = loaded.send(());
    }));
    for cover in &covers {
        assert!(view.cover_cache.get(cover).is_none());
    }
    for _ in &covers {
        ready.recv_timeout(Duration::from_secs(10)).unwrap();
    }
    assert!(view.cover_cache.poll());
    for cover in &covers {
        assert!(matches!(
            view.cover_cache.get(cover),
            Some(Some(Picture::Raster(_)))
        ));
    }
    let mut source = Source::new(view);
    let mut capture = CaptureSession::default();
    let options = CaptureOptions {
        settle_passes: 0,
        ..CaptureOptions::new(960, 740)
    };
    capture.render(&mut source, options).unwrap();
    let mut frames = Vec::with_capacity(72);
    for _ in 0..72 {
        source.handle_event(UiEvent::Wheel(WheelEvent {
            position: Point { x: 515., y: 424. },
            delta_x: 0.,
            delta_y: 24.,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::default(),
        }));
        let (_, profile) = capture.render_profiled(&mut source, options).unwrap();
        frames.push(profile);
    }
    assert!(!frames.iter().all(|frame| frame.scene_reused));
    eprintln!("adapter {:?}", capture.adapter_name());
    for (name, value) in [
        (
            "build",
            (|p: &plico_desktop::CaptureProfile| p.build_frame_ms)
                as fn(&plico_desktop::CaptureProfile) -> f64,
        ),
        ("declaration", |p| p.declaration_ms),
        ("scene", |p| p.scene_ms),
        ("draw+readback", |p| p.draw_ms),
        ("gpu", |p| p.renderer.and_then(|r| r.gpu_ms).unwrap_or(0.)),
        ("draw calls", |p| {
            p.renderer.map_or(0., |r| r.draw_calls as f64)
        }),
        ("passes", |p| p.renderer.map_or(0., |r| r.passes as f64)),
    ] {
        let mut times: Vec<_> = frames[8..].iter().map(value).collect();
        times.sort_unstable_by(f64::total_cmp);
        eprintln!("{name}: p50 {:.3}, p95 {:.3}", times[32], times[60]);
    }
}

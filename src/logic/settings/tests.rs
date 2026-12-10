//! Headless tests of settings persistence: section round trips, the startup load (missing, damaged, unknown
//! and newer sections), the debounced crash-safe writer with manual time, and the `ChangeSettingRequested` order. Files
//! live in temporary folders only.

use std::path::Path;
use std::time::Duration;

use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;

use crate::events::EventsPlugin;
use crate::events::messages::camera::CameraProfileRequested;
use crate::events::messages::settings::{
    ChangeSettingRequested, SettingRefusal, SettingRefused, SettingsChanged, SettingsFileProblem, SettingsSaveFailed,
};
use crate::logic::world::test_support::{drain, send};
use crate::sdk::camera::CameraPlugin;
use crate::sdk::camera::modes::ShoulderSide;
use crate::sdk::camera::render::{AntiAliasing, RenderProfileKind};
use crate::sdk::save::storage::SettingsRoot;
use crate::sdk::schedule::SchedulePlugin;
use crate::sdk::settings::persist::{PreservedSections, capture_sections, compose_file, parse_file};
use crate::sdk::settings::registry::FieldError;
use crate::sdk::settings::{
    AccessibilitySettings, CameraSettings, GameSettingsPlugin, SettingsPolicy, SettingsRegistry,
};
use crate::utils::testing::assert_exact_eq;

use super::change::split_key;
use super::{SettingsPersistencePlugin, SettingsWriter};

const FRAME: Duration = Duration::from_millis(100);

/// Every `SettingsChanged` so far (messages only live two frames; tests count later).
#[derive(Resource, Default)]
struct Writes(usize);

fn count_writes(mut changed: MessageReader<SettingsChanged>, mut writes: ResMut<Writes>) {
    writes.0 += changed.read().count();
}

/// The settings stack on a headless app, files in `folder` (loaded by the first update, like the game).
fn settings_app(folder: &Path) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .insert_resource(SettingsRoot(Some(folder.to_path_buf())))
        .init_resource::<Writes>()
        .add_plugins((SchedulePlugin, EventsPlugin, GameSettingsPlugin, CameraPlugin, SettingsPersistencePlugin))
        .add_systems(Last, count_writes);
    app
}

fn file(folder: &Path) -> std::path::PathBuf {
    folder.join("settings.ron")
}

/// Steps past one poll + debounce period, then until the writer is idle and clean (bounded; the write runs on the
/// IO task pool).
fn settle(app: &mut App) {
    let policy = app.world().resource::<SettingsPolicy>().clone();
    let quiet =
        Duration::from_secs_f32(policy.poll_secs * 2.0 + policy.debounce_secs).as_millis() / FRAME.as_millis() + 2;
    for _ in 0..quiet {
        app.update();
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_mins(2);
    while std::time::Instant::now() < deadline {
        app.update();
        if app.world().resource::<SettingsWriter>().is_clean() {
            return;
        }
        std::thread::yield_now();
    }
    panic!("settings writer did not settle within 2 min");
}

#[test]
fn the_three_sections_round_trip_through_the_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut first = settings_app(dir.path());
    first.update();
    let keys: Vec<&str> = first.world().resource::<SettingsRegistry>().keys().into_iter().collect();
    assert_eq!(keys, vec!["accessibility", "camera", "graphics"]);
    {
        let world = first.world_mut();
        world.resource_mut::<AccessibilitySettings>().reduced_motion = true;
        let mut camera = world.resource_mut::<CameraSettings>();
        camera.view.fov_deg = 72.5;
        camera.view.shoulder = ShoulderSide::Left;
        camera.look.invert_y = true;
        camera.comfort.shake_strength = 0.25;
        camera.graphics.profile = RenderProfileKind::Low;
        camera.graphics.aa_override = Some(AntiAliasing::Fxaa);
    }
    let text = compose_file(&capture_sections(first.world()), &PreservedSections::default()).expect("compose");
    assert!(parse_file(&text).is_ok(), "{text}");
    std::fs::write(file(dir.path()), &text).expect("write");

    let mut second = settings_app(dir.path());
    let mut profiles = MessageCursor::<CameraProfileRequested>::default();
    second.update();
    let world = second.world();
    assert!(world.resource::<AccessibilitySettings>().reduced_motion);
    let camera = world.resource::<CameraSettings>();
    assert_exact_eq!(camera.view.fov_deg, 72.5);
    assert_eq!((camera.view.shoulder, camera.look.invert_y), (ShoulderSide::Left, true));
    assert_exact_eq!(camera.comfort.shake_strength, 0.25);
    assert_eq!(camera.graphics.aa_override, Some(AntiAliasing::Fxaa));
    let orders: Vec<RenderProfileKind> = drain(&second, &mut profiles).into_iter().map(|order| order.profile).collect();
    assert_eq!(orders, vec![RenderProfileKind::Low], "the profile goes through the camera's own order");
}

#[test]
fn a_damaged_file_gives_defaults_and_is_kept_aside() {
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::write(file(dir.path()), "(version: 1, sections: {\"camera\": (version: 1, data: (fov_deg: ")
        .expect("damaged file");
    let mut app = settings_app(dir.path());
    let mut problems = MessageCursor::<SettingsFileProblem>::default();
    app.update();
    let defaults = CameraSettings::from_tuning(app.world().resource::<crate::sdk::camera::CameraTuning>());
    assert_eq!(*app.world().resource::<CameraSettings>(), defaults);
    let reported = drain(&app, &mut problems);
    assert_eq!(reported.len(), 1, "{reported:?}");
    assert_eq!(reported[0].section, None);
    assert!(
        reported[0].kept_as.as_deref().is_some_and(|kept| kept.ends_with("settings.ron.corrupt-1")),
        "{reported:?}"
    );
    assert!(!file(dir.path()).exists(), "the damaged file was moved, not overwritten");
    assert!(dir.path().join("settings.ron.corrupt-1").exists());

    // Nothing is written until the player changes something; then a fresh file appears.
    settle(&mut app);
    assert!(!file(dir.path()).exists());
    send(&mut app, ChangeSettingRequested { key: "accessibility.reduced_motion".to_owned(), value: "true".to_owned() });
    settle(&mut app);
    let text = std::fs::read_to_string(file(dir.path())).expect("fresh file");
    assert!(parse_file(&text).is_ok() && text.contains("reduced_motion:true"), "{text}");
}

#[test]
fn unknown_and_newer_sections_survive_a_save_and_bad_sections_fall_back() {
    let dir = tempfile::tempdir().expect("temp dir");
    let original = r#"(
        version: 1,
        sections: {
            "input_bindings": (version: 3, data: (jump: ["Space", "GamepadSouth"])),
            "accessibility": (version: 7, data: (reduced_motion: true, captions: Big)),
            "camera": (version: 1, data: (fov_deg: "wide")),
        },
    )"#;
    std::fs::write(file(dir.path()), original).expect("file");
    let mut app = settings_app(dir.path());
    let mut problems = MessageCursor::<SettingsFileProblem>::default();
    app.update();
    assert!(!app.world().resource::<AccessibilitySettings>().reduced_motion, "a newer section is not applied");
    let reported = drain(&app, &mut problems);
    assert_eq!(reported.iter().map(|problem| problem.section.as_deref()).collect::<Vec<_>>(), vec![Some("camera")]);

    send(&mut app, ChangeSettingRequested { key: "camera.fov_deg".to_owned(), value: "70.0".to_owned() });
    settle(&mut app);
    let text = std::fs::read_to_string(file(dir.path())).expect("file");
    let parsed = parse_file(&text).expect("valid file");
    let kept = |key: &str| parsed.sections.get(key).map(|section| (section.version, section.data.get_ron().to_owned()));
    assert_eq!(kept("input_bindings"), Some((3, r#"(jump: ["Space", "GamepadSouth"])"#.to_owned())), "{text}");
    assert_eq!(kept("accessibility").map(|(version, _)| version), Some(7), "the newer section is not downgraded");
    assert!(kept("camera").is_some_and(|(version, data)| version == 1 && data.contains("fov_deg:70.0")), "{text}");
    assert!(dir.path().join("settings.ron.bak1").exists(), "the previous file is the backup");
}

#[test]
fn writes_are_debounced_with_manual_time() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = settings_app(dir.path());
    app.update();
    settle(&mut app);
    let debounce = app.world().resource::<SettingsPolicy>().debounce_secs;
    assert!(!file(dir.path()).exists(), "no file before any change");

    // A slider drag: three changes 0.1 s apart, then quiet.
    for fov in ["61.0", "62.0", "63.0"] {
        send(&mut app, ChangeSettingRequested { key: "camera.fov_deg".to_owned(), value: fov.to_owned() });
        app.update();
    }
    assert!(!file(dir.path()).exists(), "still inside the debounce ({debounce} s)");
    settle(&mut app);
    assert_eq!(app.world().resource::<Writes>().0, 1, "one write for the whole drag");
    let text = std::fs::read_to_string(file(dir.path())).expect("file");
    assert!(text.contains("fov_deg:63.0"), "{text}");
    assert!(!dir.path().join("settings.ron.tmp").exists());
}

#[test]
fn change_setting_validates_and_applies() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = settings_app(dir.path());
    let mut refused = MessageCursor::<SettingRefused>::default();
    let mut profiles = MessageCursor::<CameraProfileRequested>::default();
    app.update();
    let change = |app: &mut App, key: &str, value: &str| {
        send(app, ChangeSettingRequested { key: key.to_owned(), value: value.to_owned() });
        app.update();
    };
    change(&mut app, "camera.fov_deg", "72.0");
    change(&mut app, "camera.shoulder", "Left");
    change(&mut app, "accessibility.reduced_motion", "true");
    change(&mut app, "graphics.aa_override", "Some(Smaa)");
    change(&mut app, "graphics.profile", "Ultra");
    assert!(drain(&app, &mut refused).is_empty());
    let camera = *app.world().resource::<CameraSettings>();
    assert_exact_eq!(camera.view.fov_deg, 72.0);
    assert_eq!(camera.view.shoulder, ShoulderSide::Left);
    assert_eq!(camera.graphics.aa_override, Some(AntiAliasing::Smaa));
    assert!(app.world().resource::<AccessibilitySettings>().reduced_motion);
    assert_eq!(
        drain(&app, &mut profiles).iter().map(|order| order.profile).collect::<Vec<_>>(),
        vec![RenderProfileKind::Ultra]
    );

    for (key, value, reason) in [
        ("camera.fov_deg", "500.0", SettingRefusal::Field(FieldError::OutOfRange)),
        ("camera.zoom", "1.0", SettingRefusal::Field(FieldError::UnknownField)),
        ("sound.volume", "1.0", SettingRefusal::UnknownSection),
        ("fov", "1.0", SettingRefusal::BadKey),
        (".fov", "1.0", SettingRefusal::BadKey),
    ] {
        change(&mut app, key, value);
        assert_eq!(drain(&app, &mut refused), vec![SettingRefused { key: key.to_owned(), reason }], "{key} = {value}");
    }
    change(&mut app, "camera.invert_y", "maybe");
    let bad = drain(&app, &mut refused);
    assert!(
        matches!(bad.as_slice(), [SettingRefused { reason: SettingRefusal::Field(FieldError::BadValue(_)), .. }]),
        "{bad:?}"
    );
    assert_exact_eq!(app.world().resource::<CameraSettings>().view.fov_deg, 72.0, "refused changes change nothing");
    assert_eq!(split_key("camera.look.x"), Some(("camera", "look.x")));
}

#[test]
fn a_change_right_before_quitting_is_written_on_exit() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = settings_app(dir.path());
    app.update();
    send(&mut app, ChangeSettingRequested { key: "camera.fov_deg".to_owned(), value: "71.0".to_owned() });
    app.world_mut().write_message(AppExit::Success);
    app.update();
    let text = std::fs::read_to_string(file(dir.path())).expect("written on exit");
    assert!(text.contains("fov_deg:71.0"), "{text}");
}

/// Steps (manual time) until a `SettingsSaveFailed` arrives (bounded; the write runs on the IO task pool).
fn until_save_fails(app: &mut App) {
    let mut failed = MessageCursor::<SettingsSaveFailed>::default();
    let deadline = std::time::Instant::now() + std::time::Duration::from_mins(2);
    while std::time::Instant::now() < deadline {
        app.update();
        if !drain(app, &mut failed).is_empty() {
            return;
        }
        std::thread::yield_now();
    }
    panic!("no SettingsSaveFailed within 2 min");
}

/// F3: a failed write keeps the change pending: it is retried after a back-off, without another change.
#[test]
fn a_failed_write_is_retried_later() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = settings_app(dir.path());
    app.update();
    // A folder in place of the file stands in for a file another program holds open: the write fails.
    std::fs::create_dir_all(file(dir.path())).expect("blocking folder");
    send(&mut app, ChangeSettingRequested { key: "camera.fov_deg".to_owned(), value: "68.0".to_owned() });
    until_save_fails(&mut app);
    std::fs::remove_dir(file(dir.path())).expect("unblock");
    settle(&mut app);
    let text = std::fs::read_to_string(file(dir.path())).expect("written by the retry");
    assert!(text.contains("fov_deg:68.0"), "{text}");
}

/// F3: a failed write is written by the exit flush, and the retries stop after `max_retries`.
#[test]
fn a_failed_write_is_flushed_on_exit_and_retries_are_bounded() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut app = settings_app(dir.path());
    let mut failed = MessageCursor::<SettingsSaveFailed>::default();
    app.update();
    std::fs::create_dir_all(file(dir.path())).expect("blocking folder");
    send(&mut app, ChangeSettingRequested { key: "camera.fov_deg".to_owned(), value: "69.0".to_owned() });
    // The first write and each retry fail once (manual time drives the back-off)...
    let policy = app.world().resource::<SettingsPolicy>().clone();
    let expected = 1 + usize::try_from(policy.max_retries).expect("small");
    let mut failures = 0;
    let deadline = std::time::Instant::now() + std::time::Duration::from_mins(2);
    while failures < expected && std::time::Instant::now() < deadline {
        app.update();
        failures += drain(&app, &mut failed).len();
        std::thread::yield_now();
    }
    assert_eq!(failures, expected);
    // ...then it stops: no write loop on a disk that keeps refusing (an hour of manual time, 10 s frames).
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(10)));
    for _ in 0..360 {
        app.update();
        assert!(drain(&app, &mut failed).is_empty(), "no retry after max_retries");
    }

    std::fs::remove_dir(file(dir.path())).expect("unblock");
    app.world_mut().write_message(AppExit::Success);
    app.update();
    let text = std::fs::read_to_string(file(dir.path())).expect("written on exit");
    assert!(text.contains("fov_deg:69.0"), "{text}");
}

#[test]
fn a_damaged_file_is_restored_from_its_backup() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut first = settings_app(dir.path());
    first.update();
    send(&mut first, ChangeSettingRequested { key: "camera.fov_deg".to_owned(), value: "66.0".to_owned() });
    settle(&mut first);
    send(&mut first, ChangeSettingRequested { key: "camera.fov_deg".to_owned(), value: "67.0".to_owned() });
    settle(&mut first);
    assert!(dir.path().join("settings.ron.bak1").exists());
    std::fs::write(file(dir.path()), "(version: 1, sections: {").expect("damage the main file");

    let mut second = settings_app(dir.path());
    let mut problems = MessageCursor::<SettingsFileProblem>::default();
    second.update();
    assert_exact_eq!(second.world().resource::<CameraSettings>().view.fov_deg, 66.0, "the backup's value");
    assert_eq!(drain(&second, &mut problems).len(), 1);
    assert!(dir.path().join("settings.ron.corrupt-1").exists());
    settle(&mut second);
    let text = std::fs::read_to_string(file(dir.path())).expect("main file rewritten");
    assert!(text.contains("fov_deg:66.0"), "{text}");
}

#[test]
fn a_file_that_cannot_be_read_is_never_replaced() {
    let dir = tempfile::tempdir().expect("temp dir");
    // A folder where the file should be stands in for a file locked by another program.
    std::fs::create_dir_all(file(dir.path())).expect("blocking folder");
    let mut app = settings_app(dir.path());
    let mut problems = MessageCursor::<SettingsFileProblem>::default();
    app.update();
    assert_eq!(drain(&app, &mut problems).len(), 1);
    send(&mut app, ChangeSettingRequested { key: "camera.fov_deg".to_owned(), value: "70.0".to_owned() });
    settle(&mut app);
    assert_exact_eq!(app.world().resource::<CameraSettings>().view.fov_deg, 70.0, "the change applies in memory");
    assert!(file(dir.path()).is_dir(), "nothing was written over it");
    assert!(!dir.path().join("settings.ron.corrupt-1").exists(), "and nothing was moved");
}

/// The settings stack plus the input stack (bindings, the rebind handler), contexts registered.
fn bindings_app(folder: &Path) -> App {
    let mut app = settings_app(folder);
    app.add_plugins(bevy::input::InputPlugin)
        .add_plugins((crate::sdk::input::InputPlugin, crate::logic::input::plugin))
        // The cursor lock reads window focus (no window plugin headless).
        .add_message::<bevy::window::WindowFocused>();
    app.finish();
    app.cleanup();
    app
}

/// Live bindings of the action entity `id` (sorted by text, for comparisons).
fn live_bindings(app: &mut App, id: &str) -> Vec<String> {
    use crate::sdk::input::InputActionId;
    use crate::sdk::input::prelude::{Binding, BindingOf};
    let action = app
        .world_mut()
        .query::<(Entity, &InputActionId)>()
        .iter(app.world())
        .find(|(_, action_id)| action_id.0 == id)
        .map(|(entity, _)| entity)
        .expect("action entity");
    let mut query = app.world_mut().query::<(&BindingOf, &Binding)>();
    let mut live: Vec<String> =
        query.iter(app.world()).filter(|(of, _)| of.0 == action).map(|(_, binding)| format!("{binding:?}")).collect();
    live.sort();
    live
}

fn rebind_jump_to_f_and_save(folder: &Path) -> String {
    use crate::events::messages::input::RebindRequested;
    let mut first = bindings_app(folder);
    first.update();
    send(&mut first, RebindRequested { action: "gameplay.jump".to_owned(), binding: "key:KeyF".to_owned() });
    settle(&mut first);
    std::fs::read_to_string(file(folder)).expect("settings written")
}

#[test]
fn a_rebind_is_saved_and_restored_after_a_restart() {
    use crate::sdk::input::BindingProfile;
    use crate::sdk::input::bindings::spawn_gameplay_actions;
    use crate::sdk::input::prelude::GameplayInput;
    let dir = tempfile::tempdir().expect("temp dir");
    let text = rebind_jump_to_f_and_save(dir.path());
    assert!(text.contains("\"input_bindings\"") && text.contains("gameplay.jump") && text.contains("KeyF"), "{text}");

    // Restart: the player's actions exist before the file is loaded, so the load rebinds live entities.
    let mut second = bindings_app(dir.path());
    let player = second.world_mut().spawn(GameplayInput).id();
    spawn_gameplay_actions(&mut second.world_mut().commands(), player);
    second.world_mut().flush();
    second.update();
    second.update();
    let jump = second.world().resource::<BindingProfile>().bindings("gameplay.jump");
    assert!(jump.contains(&crate::sdk::input::prelude::Binding::from(KeyCode::KeyF)), "{jump:?}");
    let live = live_bindings(&mut second, "gameplay.jump");
    assert!(live.iter().any(|binding| binding.contains("KeyF")), "live entities rebound: {live:?}");
    assert!(!live.iter().any(|binding| binding.contains("Space")), "the old key binding is gone: {live:?}");
}

#[test]
fn bad_bindings_in_the_file_are_refused_and_the_defaults_stay() {
    use crate::sdk::input::BindingProfile;
    let dir = tempfile::tempdir().expect("temp dir");
    let text = rebind_jump_to_f_and_save(dir.path());
    // An action id this build does not know, then a binding that conflicts (W moves the player).
    for broken in [text.replace("gameplay.jump", "gameplay.teleport"), text.replace("KeyF", "KeyW")] {
        assert_ne!(broken, text);
        std::fs::write(file(dir.path()), &broken).expect("write the edited file");
        let mut app = bindings_app(dir.path());
        let mut problems = MessageCursor::<SettingsFileProblem>::default();
        app.update();
        let problems = drain(&app, &mut problems);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].section.as_deref(), Some("input_bindings"), "{problems:?}");
        assert_eq!(*app.world().resource::<BindingProfile>(), BindingProfile::default(), "defaults stay");
    }
}

/// F2: a section the loader refuses is written back unchanged (never replaced by the defaults) until the player
/// changes that section.
#[test]
fn a_refused_section_is_kept_in_the_file_until_the_player_changes_it() {
    use crate::events::messages::input::RebindRequested;
    let dir = tempfile::tempdir().expect("temp dir");
    let text = rebind_jump_to_f_and_save(dir.path());
    // A later build where the rebind conflicts (W moves the player): the section is refused at load.
    let conflicting = text.replace("KeyF", "KeyW");
    std::fs::write(file(dir.path()), &conflicting).expect("write");
    let mut app = bindings_app(dir.path());
    let mut problems = MessageCursor::<SettingsFileProblem>::default();
    app.update();
    assert_eq!(drain(&app, &mut problems).len(), 1, "reported once");
    settle(&mut app);
    assert_eq!(std::fs::read_to_string(file(dir.path())).ok(), Some(conflicting.clone()), "not rewritten");

    // Another section changes: the file is written, the refused section rides along verbatim.
    send(&mut app, ChangeSettingRequested { key: "camera.fov_deg".to_owned(), value: "70.0".to_owned() });
    settle(&mut app);
    let written = std::fs::read_to_string(file(dir.path())).expect("file");
    assert!(written.contains("fov_deg:70.0") && written.contains("KeyW"), "{written}");
    assert!(drain(&app, &mut problems).is_empty(), "no second report");

    // The player rebinds: from now on the live bindings are what is saved.
    send(&mut app, RebindRequested { action: "gameplay.jump".to_owned(), binding: "key:KeyG".to_owned() });
    settle(&mut app);
    let written = std::fs::read_to_string(file(dir.path())).expect("file");
    assert!(written.contains("KeyG") && !written.contains("KeyW"), "{written}");
}

/// One rebind that conflicts with this build costs only that action: the other rebinds apply, the stored
/// section stays in the file as it was (for a build where it fits again), the problem is reported once.
#[test]
fn a_conflicting_rebind_costs_only_that_action() {
    use std::collections::BTreeMap;

    use crate::sdk::input::BindingProfile;
    use crate::sdk::input::prelude::Binding;
    use crate::sdk::input::settings::InputBindingsV1;

    let dir = tempfile::tempdir().expect("temp dir");
    let stored = InputBindingsV1 {
        rebound: BTreeMap::from([
            ("gameplay.jump".to_owned(), vec![Binding::from(KeyCode::KeyF)]),
            ("gameplay.crouch".to_owned(), vec![Binding::from(KeyCode::KeyW)]),
        ]),
    };
    let live = BTreeMap::from([("input_bindings".to_owned(), (1, stored.to_ron()))]);
    let text = compose_file(&live, &PreservedSections::default()).expect("compose");
    std::fs::write(file(dir.path()), &text).expect("write");

    let mut app = bindings_app(dir.path());
    let mut problems = MessageCursor::<SettingsFileProblem>::default();
    app.update();
    let reported = drain(&app, &mut problems);
    assert_eq!(reported.len(), 1, "{reported:?}");
    assert!(reported[0].reason.contains("gameplay.crouch"), "{reported:?}");
    let profile = app.world().resource::<BindingProfile>().clone();
    assert!(profile.bindings("gameplay.jump").contains(&Binding::from(KeyCode::KeyF)), "the good rebind applies");
    assert_eq!(profile.bindings("gameplay.crouch"), BindingProfile::default().bindings("gameplay.crouch"));
    settle(&mut app);
    let on_disk = std::fs::read_to_string(file(dir.path())).expect("file");
    assert!(on_disk.contains("KeyW") && on_disk.contains("KeyF"), "the stored section is kept: {on_disk}");
}

/// Rebind -> restart -> rebind back to the default -> restart: the file drops the rebind and the defaults come
/// back; a rebind through `ChangeSettingRequested` (`input_bindings.<action>`) survives a restart too.
#[test]
fn rebind_round_trips_through_restarts() {
    use crate::events::messages::input::RebindRequested;
    use crate::sdk::input::BindingProfile;
    use crate::sdk::input::prelude::Binding;

    let dir = tempfile::tempdir().expect("temp dir");
    rebind_jump_to_f_and_save(dir.path());

    let mut second = bindings_app(dir.path());
    second.update();
    let jump = second.world().resource::<BindingProfile>().bindings("gameplay.jump");
    assert!(jump.contains(&Binding::from(KeyCode::KeyF)), "{jump:?}");
    send(&mut second, RebindRequested { action: "gameplay.jump".to_owned(), binding: "key:Space".to_owned() });
    settle(&mut second);
    let text = std::fs::read_to_string(file(dir.path())).expect("file");
    assert!(!text.contains("gameplay.jump"), "back to the default: nothing stored for it: {text}");

    let mut third = bindings_app(dir.path());
    third.update();
    assert_eq!(*third.world().resource::<BindingProfile>(), BindingProfile::default(), "the defaults again");
    let value = crate::sdk::input::settings::bindings_ron(&[Binding::from(KeyCode::KeyX)]);
    send(&mut third, ChangeSettingRequested { key: "input_bindings.gameplay.crouch".to_owned(), value });
    settle(&mut third);

    let mut fourth = bindings_app(dir.path());
    fourth.update();
    let crouch = fourth.world().resource::<BindingProfile>().bindings("gameplay.crouch");
    assert_eq!(crouch, vec![Binding::from(KeyCode::KeyX)], "the order's rebind survived the restart");
}

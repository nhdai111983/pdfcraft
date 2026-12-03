//! Help ▸ Check for updates (issue #28), with stand-in release sources (no network): the source is
//! the `CheckSource` given in the services the app is built with. NexusOffice: Nexus PDF never asks a
//! release source; new versions arrive through the NexusOffice installer, and the app says so.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use craft::host::Host;
use craft::update::stack_dialogs::{UpdateCheckDialog, UpdatePromptDialog};
use craft::update::updater::CheckSource;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_engine::{Edit, FieldValue};
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_ui_egui::settings::import_json;

use crate::control::{info, services_asking};
use crate::support::AppHarness as _;

fn release(tag: &str) -> craft::update::Release {
    craft::update::Release {
        tag: tag.to_string(),
        version: craft::update::parse_version(tag),
        html_url: format!("https://github.com/storytold/pdfcraft/releases/tag/{tag}"),
        ..Default::default()
    }
}

/// `Ok(Some(tag))` is a newer release, `Ok(None)` is up to date.
fn source(answer: Result<Option<&str>, &str>) -> CheckSource {
    let answer = answer.map(|tag| tag.map(release)).map_err(craft::update::CheckError::from);
    Arc::new(move || answer.clone())
}

/// A source that counts the times it is asked and always offers `v99.0.0`.
fn counting_source(calls: &Arc<AtomicUsize>) -> CheckSource {
    let calls = calls.clone();
    Arc::new(move || {
        calls.fetch_add(1, SeqCst);
        Ok(Some(release("v99.0.0")))
    })
}

/// An app on the default host whose update check asks `source`.
fn app_asking(source: CheckSource) -> PdfCraftApp {
    let host = Arc::new(Host::builder(info()).build());
    let mut app = PdfCraftApp::with_host(host, services_asking(Some(source)));
    app.set_option(&egui::Context::default(), "language", "en").unwrap();
    app
}

fn harness(answer: Result<Option<&str>, &str>) -> Harness<'static, PdfCraftApp> {
    let source = source(answer);
    Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        app_asking(source)
    })
}

/// Run frames until the background check has reported. By what the dialog shows, with the
/// same 30-second deadline as `support::wait_until`, not for a fixed second: under load the
/// check's thread can take longer (#1277).
fn settle(h: &mut Harness<'static, PdfCraftApp>) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        h.run_steps(2);
        if h.query_by_label_contains("Checking for updates").is_none() {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "timed out waiting for the update check");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.run_steps(2);
}

/// Whether an update dialog is on the host: the check's result or the prompt of a found release.
fn update_dialog_open(h: &Harness<'static, PdfCraftApp>) -> bool {
    h.state().dialogs.is_open::<UpdateCheckDialog>() || h.state().dialogs.is_open::<UpdatePromptDialog>()
}

/// NexusOffice: Help ▸ Check for updates asks no release source (upstream's would be
/// `storytold/pdfcraft`) and opens no update dialog; it says new versions come with the
/// NexusOffice installer.
#[test]
fn check_for_updates_points_at_the_nexusoffice_installer() {
    let calls = Arc::new(AtomicUsize::new(0));
    let source = counting_source(&calls);
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        app_asking(source)
    });
    assert!(h.execute("help.check_updates"));
    settle(&mut h);
    let shown = crate::support::shown_notice(&h);
    assert!(shown.as_deref().is_some_and(|t| t.contains("NexusOffice installer")), "the installer is named: {shown:?}");
    assert!(!update_dialog_open(&h), "no update dialog");
    assert_eq!(calls.load(SeqCst), 0, "no release source is asked");
}

#[test]
fn check_for_updates_speaks_vietnamese() {
    let mut h = harness(Ok(Some("v99.0.0")));
    h.state_mut().set_option(&egui::Context::default(), "language", "vi").unwrap();
    h.run_steps(2);
    assert!(h.execute("help.check_updates"));
    settle(&mut h);
    let shown = crate::support::shown_notice(&h);
    assert!(shown.as_deref().is_some_and(|t| t.contains("được cập nhật qua trình cài đặt NexusOffice")), "{shown:?}");
}

/// The desktop app's start, with `settings` applied, and the count of what the source was asked.
fn started_with(settings: &'static str) -> (Harness<'static, PdfCraftApp>, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let source = counting_source(&calls);
    let h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = app_asking(source);
            app.set_startup_update_check(true);
            app.apply_settings(&import_json(settings).0);
            app
        }
    });
    (h, calls)
}

/// Run frames for `time`, or until the source has been asked. The check at start shows nothing
/// while it runs, so `settle` can't wait for it.
fn run_until_asked(h: &mut Harness<'static, PdfCraftApp>, calls: &AtomicUsize, time: std::time::Duration) {
    let deadline = std::time::Instant::now() + time;
    while calls.load(SeqCst) == 0 && std::time::Instant::now() < deadline {
        h.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Whether the settings the app would save have the check at start on; an app that saved no value
/// has the default, which is on.
fn check_at_start_saved(app: &PdfCraftApp) -> bool {
    app.settings_snapshot().layout.update_check_at_start.unwrap_or(true)
}

/// NexusOffice: the check at start never reaches the network, whether its preference is on (the
/// default, as upstream's) or off, and the choice is still kept.
#[test]
fn the_check_at_start_never_reaches_the_network() {
    let calls = Arc::new(AtomicUsize::new(0));
    assert!(check_at_start_saved(&app_asking(counting_source(&calls))), "on by default");

    let (mut h, calls) = started_with("{}");
    run_until_asked(&mut h, &calls, std::time::Duration::from_secs(2));
    assert_eq!(calls.load(SeqCst), 0, "on, nothing is asked at start either");
    assert!(!update_dialog_open(&h));

    let (mut h, calls) = started_with(r#"{"update_check_at_start": false}"#);
    run_until_asked(&mut h, &calls, std::time::Duration::from_millis(500));
    assert_eq!(calls.load(SeqCst), 0, "nothing is asked at start");

    let mut restarted = app_asking(source(Ok(None)));
    restarted.apply_settings(&h.state().settings_snapshot());
    assert!(!check_at_start_saved(&restarted), "the choice is kept");

    // Help ▸ Check for updates asks nothing either.
    assert!(h.execute("help.check_updates"));
    settle(&mut h);
    assert_eq!(calls.load(SeqCst), 0);
    assert!(!update_dialog_open(&h));
}

#[test]
fn settings_from_the_old_opt_in_leave_the_check_at_start_on() {
    let mut app = app_asking(source(Ok(None)));
    app.apply_settings(&import_json(r#"{"check_updates_at_start": false}"#).0);
    assert!(check_at_start_saved(&app), "a key of the removed option decides nothing");
    assert_ne!(app.settings_snapshot().layout.update_check_at_start, Some(false));
}

/// NexusOffice: an update the updater has ready (upstream's Restart to Update) is never offered:
/// Help ▸ Check for updates opens no dialog, so there is no restart to ask about, and the app stays
/// open with its unsaved change.
#[test]
fn a_ready_update_is_never_offered_and_unsaved_work_stays() {
    let bytes = include_bytes!("../data/form.pdf").to_vec();
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let updater = craft::update::updater::Updater::ready_for_tests(&pdfcraft_ui_egui::UPDATE_APP, "0.1.0", release("v99.0.0"), || Ok(()));
        let host = Arc::new(Host::builder(info()).build());
        let mut app = PdfCraftApp::with_host(host, services_asking(None).with_updater(updater));
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app
    });
    h.run_steps(2);
    let app = h.state_mut();
    app.open_bytes(&egui::Context::default(), "source.pdf", None, bytes).unwrap();
    assert!(app.apply_edit(&egui::Context::default(), Edit::SetFieldValue { name: "name".into(), value: FieldValue::Text("Changed".into()) }));
    assert!(h.execute("help.check_updates"));
    settle(&mut h);
    assert!(!update_dialog_open(&h), "no update dialog, so no Restart to Update");
    assert!(h.query_by_label_contains("Restart to Update").is_none());
    assert!(h.state().first_dirty().is_some(), "the change is still unsaved");
    assert!(!h.output().viewport_output.values().any(|v| v.commands.iter().any(|c| matches!(c, egui::ViewportCommand::Close))), "the app stays open");
}

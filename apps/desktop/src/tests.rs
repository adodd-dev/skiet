use crate::Desktop;
use gpui_kit::{AppContext as _, TestAppContext, base::Root, px, size, test::TestWindowExt};

#[gpui_kit::test]
fn choosing_and_removing_a_file_leaves_the_original_alone(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("report.txt");
    std::fs::write(&file, b"notes").unwrap();

    cx.update(gpui_kit::init);
    let handle = cx.open_window(size(px(640.), px(480.)), |window, cx| {
        let view = cx.new(|cx| Desktop::new(window, cx));
        Root::new(view, window, cx)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let first_mode = window.find("theme").label().unwrap().to_owned();
        assert!(matches!(first_mode.as_str(), "Dark mode" | "Light mode"));
        window.click("theme", cx);
        let next_mode = if first_mode == "Dark mode" {
            "Light mode"
        } else {
            "Dark mode"
        };
        assert_eq!(window.find("theme").label(), Some(next_mode));
        window.click("theme", cx);
        assert_eq!(window.find("theme").label(), Some(first_mode.as_str()));
        let shortcut = if cx.platform_info().is_mac() {
            "Cmd+O"
        } else {
            "Ctrl+O"
        };
        assert_eq!(window.find("shortcut").value(), Some(shortcut));
        window.click("choose", cx);
    })
    .unwrap();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|opts| {
        assert!(opts.files && opts.multiple && !opts.directories);
        Some(vec![file.clone()])
    });
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("summary").label(), Some("1 file, 5 B"));
        assert_eq!(
            window.find("remove-0").label(),
            Some("Remove report.txt from the list")
        );
        window.click("remove-0", cx);
        assert_eq!(window.find("summary").label(), Some("No files selected"));
    })
    .unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"notes");
}

#[gpui_kit::test]
fn keyboard_review_and_cancel_preserve_the_other_files(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("one");
    let second = dir.path().join("two");
    std::fs::write(&first, b"1").unwrap();
    std::fs::write(&second, b"22").unwrap();

    cx.update(gpui_kit::init);
    let handle = cx.open_window(size(px(480.), px(360.)), |window, cx| {
        let view = cx.new(|cx| Desktop::new(window, cx));
        Root::new(view, window, cx)
    });
    let shortcut = if cx.update(|cx| cx.platform_info().is_mac()) {
        "cmd-o"
    } else {
        "ctrl-o"
    };
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.press(shortcut, cx);
    })
    .unwrap();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![first, second.clone()]));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("summary").label(), Some("2 files, 3 B"));
        window.press("tab", cx);
        window.press("down", cx);
        window.press(shortcut, cx);
    })
    .unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![second.clone()]));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.press("delete", cx);
        assert_eq!(window.find("summary").label(), Some("1 file, 1 B"));
        window.press(shortcut, cx);
    })
    .unwrap();
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("summary").label(), Some("1 file, 1 B"));
    })
    .unwrap();
    assert_eq!(std::fs::read(second).unwrap(), b"22");
}

#[gpui_kit::test]
fn a_mixed_drop_separates_skipped_paths_from_the_total(cx: &mut TestAppContext) {
    use gpui_kit::{ExternalPaths, FileDropEvent, InputEvent as _, point};
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("report.txt");
    std::fs::write(&file, b"notes").unwrap();
    let paths = ExternalPaths(
        [file.clone(), file, dir.path().into()]
            .into_iter()
            .collect(),
    );
    let position = point(px(205.), px(140.));

    cx.update(gpui_kit::init);
    let handle = cx.open_window(size(px(640.), px(480.)), |window, cx| {
        let view = cx.new(|cx| Desktop::new(window, cx));
        Root::new(view, window, cx)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        for event in [
            FileDropEvent::Entered { position, paths },
            FileDropEvent::Submit { position },
            FileDropEvent::Ended,
        ] {
            window.dispatch_event(event.to_platform_input(), cx);
        }
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("summary").label(), Some("1 file, 5 B"));
        assert_eq!(window.find("skipped").label(), Some("Review 2 skipped"));
        window.click("skipped", cx);
        assert_eq!(window.find("skipped").label(), Some("Back to selection"));
        window.click("skipped", cx);
        assert_eq!(window.find("summary").label(), Some("1 file, 5 B"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn checks_include_queued_paths_and_keep_skip_reasons(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("report.txt");
    std::fs::write(&file, b"notes").unwrap();
    cx.update(gpui_kit::init);
    let handle = cx.open_window(size(px(480.), px(360.)), |window, cx| {
        let view = cx.new(|cx| {
            let mut desktop = Desktop::new(window, cx);
            desktop.enqueue(vec![file.clone(); 300], cx);
            desktop.enqueue(vec![dir.path().join("missing")], cx);
            desktop
        });
        Root::new(view, window, cx)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("check-count").value(), Some("0 of 301 checked"));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_all("check-count").is_empty());
        assert_eq!(window.find("summary").label(), Some("1 file, 5 B"));
        assert_eq!(window.find("skipped").label(), Some("Review 300 skipped"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn compact_details_include_the_full_name_and_unreviewed_skips(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let name = "A long file name that gets shortened to fit the compact view.txt";
    let file = dir.path().join(name);
    let other = dir.path().join("other");
    std::fs::write(&file, b"notes").unwrap();
    std::fs::write(&other, b"notes").unwrap();
    cx.update(gpui_kit::init);
    let handle = cx.open_window(crate::compact_size(), |window, cx| {
        let view = cx.new(|cx| Desktop::new(window, cx));
        Root::new(view, window, cx)
    });
    for batch in [vec![file.clone(), file], vec![other]] {
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("choose", cx);
        })
        .unwrap();
        cx.simulate_path_prompt_response(|_| Some(batch));
        cx.run_until_parked();
    }
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("skipped").label(), Some("Review 1 skipped"));
        let expected = format!("{name} and 1 more");
        assert_eq!(window.find("file-detail").value(), Some(expected.as_str()));
    })
    .unwrap();
}

#[gpui_kit::test]
fn compact_view_keeps_the_selection_and_restores_the_original_size(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("report.txt");
    std::fs::write(&file, b"notes").unwrap();
    let original = size(px(706.), px(510.));
    cx.update(gpui_kit::init);
    let handle = cx.open_window(original, |window, cx| {
        let view = cx.new(|cx| Desktop::new(window, cx));
        Root::new(view, window, cx)
    });
    let small = cx
        .update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("compact").label(), Some("Compact view"));
            window.click("compact", cx);
            window.bounds().size
        })
        .unwrap();
    assert!(small.height < px(360.));
    cx.simulate_window_resize(handle.into(), small);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("compact").label(), Some("Expand window"));
        assert_eq!(
            window.find("file-detail").value(),
            Some("Files stay on this computer.")
        );
        window.click("choose", cx);
    })
    .unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![file.clone(), file.clone()]));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("summary").label(), Some("1 file, 5 B"));
        assert_eq!(window.find("skipped").label(), Some("Review 1 skipped"));
        window.press("escape", cx);
        assert_eq!(window.bounds().size, original);
    })
    .unwrap();
    cx.simulate_window_resize(handle.into(), original);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("remove-0").label(),
            Some("Remove report.txt from the list")
        );
        window.click("skipped", cx);
        assert_eq!(window.find("skipped").label(), Some("Back to selection"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn shrinking_a_focused_list_keeps_escape_and_review_working(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("brief.txt");
    std::fs::write(&file, b"notes").unwrap();
    cx.update(gpui_kit::init);
    let normal = size(px(780.), px(550.));
    let handle = cx.open_window(normal, |window, cx| {
        let view = cx.new(|cx| {
            let mut desktop = Desktop::new(window, cx);
            desktop.enqueue(vec![file.clone(), file], cx);
            desktop
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.press("tab", cx);
        window.press("end", cx);
    })
    .unwrap();
    cx.simulate_window_resize(handle.into(), crate::compact_size());
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        assert_eq!(window.bounds().size, normal);
    })
    .unwrap();
    cx.simulate_window_resize(handle.into(), crate::compact_size());
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("skipped", cx);
        assert_eq!(window.bounds().size, normal);
    })
    .unwrap();
    cx.simulate_window_resize(handle.into(), normal);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("title").label(), Some("Skipped files"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn setup_previews_the_trimmed_name_while_typing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let device = crate::device::test_device(dir.path());
    cx.update(gpui_kit::init);
    let handle = cx.open_window(size(px(780.), px(550.)), |window, cx| {
        let view = cx.new(|cx| {
            let mut desktop = Desktop::new(window, cx);
            desktop.edit_device(device, window, cx);
            desktop
        });
        Root::new(view, window, cx)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.press(
            if cx.platform_info().is_mac() {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        window.input("  Café  ", cx);
        assert_eq!(window.find("preview-name").value(), Some("Café"));
        assert_eq!(
            window.find("name-count").value(),
            Some("4 of 32 characters")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn first_launch_and_rename_keep_the_fingerprint_and_selected_files(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let device = crate::device::test_device(dir.path());
    let label = format!("Device fingerprint {}", device.fingerprint());
    let copy = device.clone();
    let select_all = if cx.update(|cx| cx.platform_info().is_mac()) {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    cx.update(gpui_kit::init);
    let handle = cx.open_window(size(px(480.), px(360.)), |window, cx| {
        let view = cx.new(|cx| {
            let mut desktop = Desktop::new(window, cx);
            desktop.edit_device(copy, window, cx);
            desktop
        });
        Root::new(view, window, cx)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("wordmark").value(), Some("Skiet"));
        assert_eq!(window.find("title").label(), Some("Set up this computer"));
        assert_eq!(window.find("fingerprint").value(), Some(label.as_str()));
        window.press(select_all, cx);
        window.press("backspace", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("problem").label(),
            Some("Enter a name with 1 to 32 characters on one line.")
        );
        window.input("Office", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("local-name").value(),
            Some("This computer: Office")
        );
        window.click("choose", cx);
    })
    .unwrap();
    let file = dir.path().join("notes.txt");
    std::fs::write(&file, b"notes").unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![file]));
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("device", cx);
        assert_eq!(window.find("title").label(), Some("This computer"));
        assert_eq!(window.find("fingerprint").value(), Some(label.as_str()));
        window.press(select_all, cx);
        window.input("Discard", cx);
        window.click("cancel", cx);
        assert_eq!(device.reopen().name.as_deref(), Some("Office"));
        window.click("device", cx);
        window.click("back", cx);
        assert_eq!(window.find("summary").label(), Some("1 file, 5 B"));
        window.click("device", cx);
        window.press(select_all, cx);
        window.input("Desk", cx);
        window.click("save", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("summary").label(), Some("1 file, 5 B"));
        assert_eq!(
            window.find("local-name").value(),
            Some("This computer: Desk")
        );
        window.click("device", cx);
        assert_eq!(window.find("fingerprint").value(), Some(label.as_str()));
    })
    .unwrap();
    assert_eq!(device.reopen().name.as_deref(), Some("Desk"));
}

#[gpui_kit::test]
fn locked_credentials_still_allow_local_file_review(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let handle = cx.open_window(size(px(480.), px(360.)), |window, cx| {
        let view = cx.new(|cx| {
            let mut desktop = Desktop::new(window, cx);
            desktop.page = crate::Page::Problem(crate::device::Error::Locked);
            desktop
        });
        Root::new(view, window, cx)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("retry").label(), Some("Try again"));
        window.click("local", cx);
        assert_eq!(window.find("device").label(), Some("Retry setup"));
        window.click("choose", cx);
    })
    .unwrap();
    assert!(cx.did_prompt_for_paths());
}

#[gpui_kit::test]
fn concurrent_setup_can_reload_without_restarting(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let device = crate::device::test_device(dir.path());
    device.save("From the other window").unwrap();
    cx.update(gpui_kit::init);
    let handle = cx.open_window(size(px(480.), px(360.)), |window, cx| {
        let view = cx.new(|cx| {
            let mut desktop = Desktop::new(window, cx);
            desktop.edit_device(device, window, cx);
            desktop
        });
        Root::new(view, window, cx)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("save", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("retry").label(), Some("Reload"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn saving_a_name_disables_both_ways_back_to_files(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let device = crate::device::test_device(dir.path())
        .save("Study PC")
        .unwrap();
    cx.update(gpui_kit::init);
    let handle = cx.open_window(size(px(480.), px(360.)), |window, cx| {
        let view = cx.new(|cx| {
            let mut desktop = Desktop::new(window, cx);
            desktop.edit_device(device, window, cx);
            desktop.saving = true;
            desktop
        });
        Root::new(view, window, cx)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("cancel").disabled(), Some(true));
        assert_eq!(window.find("back").disabled(), Some(true));
    })
    .unwrap();
}

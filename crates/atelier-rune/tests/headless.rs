//! Headless runtime and token parity tests for `atelier-rune`.

use atelier_rune::prelude::*;
use rune::{Cx, El, Env, Runtime, col};

#[test]
fn all_six_themes_build_and_attach_atelier_tokens() {
    for direction in Direction::ALL {
        for appearance in Appearance::ALL {
            let k = kit(direction, appearance);
            assert_eq!(k.dark, appearance.is_dark());
            let at = atelier(&k);
            assert_eq!(at.direction, direction);
            assert_eq!(at.appearance, appearance);
            assert_eq!(
                k.metrics.popup_backdrop.is_some(),
                direction == Direction::Glass,
                "only Glass enables frosted popup backdrops"
            );
            assert_eq!(
                at.hairline,
                if direction == Direction::Mono {
                    0.5
                } else {
                    1.0
                }
            );
        }
    }
}

#[test]
fn touch_kit_enforces_android_hit_target_floor() {
    let k = touch_kit(Direction::Glass, Appearance::Dark);
    let at = atelier(&k);
    assert!(at.touch);
    assert!(ControlSize::Small.height(&k) >= 44.0);
    assert!(ControlSize::Medium.height(&k) >= 44.0);
    assert!(ControlSize::Large.height(&k) >= 44.0);
    assert!(at.density.row >= 44.0);
}

#[test]
fn all_icons_and_logos_use_current_color() {
    assert!(!IconName::ALL.is_empty());
    assert_eq!(ProviderLogo::ALL.len(), 4);
    for &name in IconName::ALL {
        let ic = name.icon();
        assert_eq!(ic.name, name.name());
        assert!(ic.view > 0.0);
        assert!(
            ic.body.contains("currentColor"),
            "icon {} should inherit tint via currentColor",
            ic.name
        );
    }
    for &logo in ProviderLogo::ALL {
        let ic = logo.icon();
        assert!(ic.view > 0.0);
        assert!(ic.body.contains("currentColor"));
    }
}

#[test]
fn meter_position_matches_atelier_floor() {
    assert_eq!(meter_position(METER_FLOOR_DB), 0.0);
    assert_eq!(meter_position(-120.0), 0.0);
    assert_eq!(meter_position(0.0), 1.0);
    assert!((meter_position(-30.0) - 0.5).abs() < 1e-4);
}

#[test]
fn rating_after_press_toggles_and_updates() {
    assert_eq!(rating_after_press(0, 3), 3);
    assert_eq!(rating_after_press(3, 3), 0);
    assert_eq!(rating_after_press(3, 5), 5);
}

#[derive(Default)]
struct CounterState {
    clicks: u32,
}

fn counter_view(s: &CounterState, _: &mut Cx<CounterState>) -> El {
    let k = touch_kit(Direction::Glass, Appearance::Dark);
    col().w_full().h_full().padding(16.0).child(
        Button::new(format!("Count: {}", s.clicks))
            .key("inc-btn")
            .primary()
            .on_press(|s: &mut CounterState| s.clicks += 1)
            .build(&k),
    )
}

#[test]
fn headless_button_press_updates_state_and_meets_touch_height() {
    let env = Env::new(true, 2.0);
    let mut rt = Runtime::new(CounterState::default(), counter_view, (390.0, 844.0), env);
    rt.frame(0.0);

    let btn = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("inc-btn"))
        .expect("inc-btn present");
    assert!(
        btn.rect[3] >= 44.0,
        "touch button height should be >= 44pt, got {}",
        btn.rect[3]
    );

    let (x, y) = rt.find("inc-btn").expect("inc-btn center");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.clicks, 1);
}

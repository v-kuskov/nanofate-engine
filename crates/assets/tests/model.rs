// SPDX-License-Identifier: GPL-3.0-or-later

//! The Model Asset: the Threshold of one detail level, and the range it holds.

use assets::Threshold;

#[test]
fn a_threshold_holds_a_percentage_of_screen_height_from_zero_through_one_hundred() {
    assert_eq!(Threshold::ZERO.get(), 0);
    for value in 0..=Threshold::MAX {
        let threshold =
            Threshold::new(value).unwrap_or_else(|| panic!("the threshold {value} exists"));
        assert_eq!(threshold.get(), value);
    }
}

#[test]
fn a_threshold_above_one_hundred_percent_does_not_exist() {
    for value in Threshold::MAX + 1..=u8::MAX {
        assert!(
            Threshold::new(value).is_none(),
            "the threshold {value} exists"
        );
    }
}

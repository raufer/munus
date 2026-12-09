// SPDX-License-Identifier: Apache-2.0
//! The floor's parts, each a test of its own: every vector of `spec/passed.txt` whose place is
//! one number past a multiple of twenty-four, replayed on the agreeing driver of `keys`.

use super::{AGREED, agree_over};

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the first part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 0 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_first_part_of_the_floor() {
    assert_eq!(agree_over(0), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the second part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 1 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_second_part_of_the_floor() {
    assert_eq!(agree_over(1), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the third part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 2 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_third_part_of_the_floor() {
    assert_eq!(agree_over(2), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the fourth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 3 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_fourth_part_of_the_floor() {
    assert_eq!(agree_over(3), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the fifth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 4 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_fifth_part_of_the_floor() {
    assert_eq!(agree_over(4), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the sixth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 5 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_sixth_part_of_the_floor() {
    assert_eq!(agree_over(5), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the seventh part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 6 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_seventh_part_of_the_floor() {
    assert_eq!(agree_over(6), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the eighth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 7 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_eighth_part_of_the_floor() {
    assert_eq!(agree_over(7), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the ninth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 8 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_ninth_part_of_the_floor() {
    assert_eq!(agree_over(8), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the tenth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 9 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_tenth_part_of_the_floor() {
    assert_eq!(agree_over(9), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the eleventh part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 10 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_eleventh_part_of_the_floor() {
    assert_eq!(agree_over(10), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twelfth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 11 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twelfth_part_of_the_floor() {
    assert_eq!(agree_over(11), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the thirteenth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 12 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_thirteenth_part_of_the_floor() {
    assert_eq!(agree_over(12), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the fourteenth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 13 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_fourteenth_part_of_the_floor() {
    assert_eq!(agree_over(13), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the fifteenth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 14 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_fifteenth_part_of_the_floor() {
    assert_eq!(agree_over(14), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the sixteenth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 15 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_sixteenth_part_of_the_floor() {
    assert_eq!(agree_over(15), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the seventeenth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 16 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_seventeenth_part_of_the_floor() {
    assert_eq!(agree_over(16), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the eighteenth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 17 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_eighteenth_part_of_the_floor() {
    assert_eq!(agree_over(17), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the nineteenth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 18 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_nineteenth_part_of_the_floor() {
    assert_eq!(agree_over(18), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twentieth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 19 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twentieth_part_of_the_floor() {
    assert_eq!(agree_over(19), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-first part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 20 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_first_part_of_the_floor() {
    assert_eq!(agree_over(20), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-second part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 21 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_second_part_of_the_floor() {
    assert_eq!(agree_over(21), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-third part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 22 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_third_part_of_the_floor() {
    assert_eq!(agree_over(22), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the twenty-fourth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 23 past a multiple of twenty-four,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held` and `Overlapping` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_twenty_fourth_part_of_the_floor() {
    assert_eq!(agree_over(23), AGREED);
}

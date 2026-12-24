//! Chooses what a break contains.

use crate::exercise::{Exercise, Library};
use crate::settings::Settings;
use std::collections::BTreeMap;

/// A stretch routine of about the chosen length. The exercises that have rested longest go first, so
/// the routine changes from break to break; they are then done in the user's order.
pub fn stretch(library: &Library, settings: &Settings, last_used: &BTreeMap<String, u64>) -> Vec<Exercise> {
    let target = u64::from(settings.routine_min) * 60_000;
    let most = target + target / 10;
    let mut pool: Vec<(usize, &Exercise)> =
        settings.in_order(library).into_iter().enumerate().filter(|(_, e)| !e.is_walk() && settings.is_on(e)).collect();
    pool.sort_by_key(|(index, e)| (last_used.get(&e.id).copied().unwrap_or(0), *index));
    let mut total = 0;
    let mut chosen = Vec::new();
    for (index, exercise) in pool {
        if chosen.is_empty() || total + exercise.total_ms() <= most {
            total += exercise.total_ms();
            chosen.push((index, exercise));
        }
    }
    chosen.sort_by_key(|(index, _)| *index);
    let mut routine: Vec<Exercise> = chosen.into_iter().map(|(_, e)| e.clone()).collect();
    // A long routine with time left over ends with a walk.
    if total + 60_000 <= target && settings.walk_every > 0 {
        routine.extend(walk(library, settings));
    }
    routine
}

pub fn walk(library: &Library, settings: &Settings) -> Option<Exercise> {
    library.exercises.iter().find(|e| e.is_walk() && settings.is_on(e)).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(routine: &[Exercise]) -> Vec<&str> {
        routine.iter().map(|e| e.id.as_str()).collect()
    }

    fn minutes(routine_min: u32) -> Settings {
        Settings { routine_min, ..Settings::default() }
    }

    #[test]
    fn routines_have_about_the_chosen_length() {
        let library = Library::bundled();
        for (length, low, high) in [(1, 40, 60), (3, 130, 180), (5, 270, 330)] {
            let routine = stretch(&library, &minutes(length), &BTreeMap::new());
            let total = routine.iter().map(Exercise::total_ms).sum::<u64>() / 1000;
            assert!((low..=high).contains(&total), "{length} min gave {total} s: {:?}", ids(&routine));
            assert!(!ids(&routine).contains(&"doorway"), "a doorway is not part of a desk routine");
        }
    }

    #[test]
    fn every_exercise_gets_its_turn() {
        let library = Library::bundled();
        let mut used = BTreeMap::new();
        let mut seen = std::collections::BTreeSet::new();
        for turn in 1..=8 {
            for exercise in stretch(&library, &minutes(1), &used) {
                used.insert(exercise.id.clone(), turn);
                seen.insert(exercise.id);
            }
        }
        assert_eq!(seen.len(), 8, "{seen:?}");
    }

    #[test]
    fn a_routine_follows_the_users_order() {
        let library = Library::bundled();
        let mut settings = minutes(3);
        settings.exercise_order = vec!["eyes".into(), "gone".into(), "wrist".into()];
        let routine = stretch(&library, &settings, &BTreeMap::new());
        assert_eq!(ids(&routine)[..3], ["eyes", "wrist", "neck_side"]);
    }

    #[test]
    fn exercises_can_be_switched_on_and_off() {
        let library = Library::bundled();
        let mut settings = minutes(5);
        settings.exercises = [("doorway".into(), true), ("walk".into(), false), ("eyes".into(), false)].into();
        let routine = stretch(&library, &settings, &BTreeMap::new());
        assert!(!ids(&routine).contains(&"eyes") && !ids(&routine).contains(&"walk"), "{:?}", ids(&routine));
        for id in ["neck_side", "chin_tuck", "seated_twist", "upper_trap", "wrist"] {
            settings.exercises.insert(id.into(), false);
        }
        let routine = stretch(&library, &settings, &BTreeMap::new());
        assert_eq!(ids(&routine), ["shoulder_rolls", "thoracic", "doorway"]);
        assert_eq!(walk(&library, &settings), None);
        for exercise in &library.exercises {
            settings.exercises.insert(exercise.id.clone(), false);
        }
        assert!(stretch(&library, &settings, &BTreeMap::new()).is_empty());
    }
}

//! Zooming the deck: the levels that Ctrl+scroll, Ctrl with +, −, and
//! 0, and the menu's stepper move through, and what a level means in
//! pixels.

use crate::config::DeckZoom;

/// The deck's zoom levels, as percentages of its natural size.
pub const DECK_LEVELS: [u16; 11] = [50, 60, 70, 80, 90, 100, 110, 125, 150, 175, 200];

/// A move through the levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// One level larger.
    In,
    /// One level smaller.
    Out,
    /// Back to the deck fitted to the window.
    Reset,
}

/// The level one step from `percent` along `levels`, or `None` past
/// their end. `percent` need not be a level itself: a fitted deck
/// steps from whatever fitting amounts to.
fn next_level(levels: &[u16], percent: f32, step: Step) -> Option<u16> {
    // Half a percent of slack keeps float noise from repeating a level.
    match step {
        Step::In => levels
            .iter()
            .copied()
            .find(|&level| f32::from(level) > percent + 0.5),
        Step::Out => levels
            .iter()
            .rev()
            .copied()
            .find(|&level| f32::from(level) < percent - 0.5),
        Step::Reset => None,
    }
}

/// The scale that fits a deck of `natural_width` into `available_width`
/// logical pixels: no larger than its natural size, and no smaller
/// than the smallest zoom level, where the legends stop being legible.
pub fn fit_factor(natural_width: f32, available_width: f32) -> f32 {
    if natural_width <= 0.0 {
        return 1.0;
    }
    let smallest = f32::from(DECK_LEVELS[0]) / 100.0;
    (available_width / natural_width).clamp(smallest, 1.0)
}

impl DeckZoom {
    /// The zoom as a scale of the deck's natural size, for a deck
    /// `natural_width` wide with `available_width` to draw in.
    pub fn factor(self, natural_width: f32, available_width: f32) -> f32 {
        match self {
            Self::Fit => fit_factor(natural_width, available_width),
            Self::Percent(percent) => f32::from(percent) / 100.0,
        }
    }

    /// A stored level brought within the levels offered.
    pub fn clamped(self) -> Self {
        match self {
            Self::Fit => Self::Fit,
            Self::Percent(percent) => {
                Self::Percent(percent.clamp(DECK_LEVELS[0], DECK_LEVELS[DECK_LEVELS.len() - 1]))
            }
        }
    }

    /// One step from this level; `fit_percent` is what fitting the
    /// deck currently amounts to, where a step from `Fit` starts.
    pub fn stepped(self, step: Step, fit_percent: f32) -> Self {
        match step {
            Step::Reset => Self::Fit,
            Step::In | Step::Out => {
                let from = match self {
                    Self::Fit => fit_percent,
                    Self::Percent(percent) => f32::from(percent),
                };
                next_level(&DECK_LEVELS, from, step).map_or(self, Self::Percent)
            }
        }
    }

    /// Whether a step changes anything: "+" at the largest level and
    /// "−" at the smallest do not.
    pub fn can_step(self, step: Step, fit_percent: f32) -> bool {
        self.stepped(step, fit_percent) != self
    }

    /// The level as the menu names it.
    pub fn label(self) -> String {
        match self {
            Self::Fit => "Fit".to_owned(),
            Self::Percent(percent) => format!("{percent}%"),
        }
    }
}

/// Ctrl+scroll over the deck, as steps: whole notches of the wheel
/// become steps and the remainder waits for the next turn, so a
/// touchpad's many small moves add up to the steps a wheel would make.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wheel(f32);

impl Wheel {
    /// How far a touchpad scrolls for one step, in pixels: about a
    /// wheel's notch.
    pub const PIXELS_PER_NOTCH: f32 = 30.0;

    /// Turn the wheel by `notches`, up being positive, and return the
    /// steps that amounts to: in for up, out for down.
    pub fn turn(&mut self, notches: f32) -> Vec<Step> {
        self.0 += notches;
        let mut steps = Vec::new();
        while self.0 >= 1.0 {
            steps.push(Step::In);
            self.0 -= 1.0;
        }
        while self.0 <= -1.0 {
            steps.push(Step::Out);
            self.0 += 1.0;
        }
        steps
    }

    /// Forget a turn left unfinished: Ctrl was let go.
    pub fn rest(&mut self) {
        self.0 = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_step_from_on_and_off_the_ladder() {
        assert_eq!(next_level(&DECK_LEVELS, 100.0, Step::In), Some(110));
        assert_eq!(next_level(&DECK_LEVELS, 100.0, Step::Out), Some(90));
        // A fitted deck at 83% steps to the levels around it.
        assert_eq!(next_level(&DECK_LEVELS, 83.2, Step::In), Some(90));
        assert_eq!(next_level(&DECK_LEVELS, 83.2, Step::Out), Some(80));
        // Nothing past either end.
        assert_eq!(next_level(&DECK_LEVELS, 200.0, Step::In), None);
        assert_eq!(next_level(&DECK_LEVELS, 50.0, Step::Out), None);
        // Float noise does not repeat a level.
        assert_eq!(next_level(&DECK_LEVELS, 109.999, Step::In), Some(125));
        assert_eq!(next_level(&DECK_LEVELS, 90.001, Step::Out), Some(80));
    }

    #[test]
    fn fitting_shrinks_only_as_far_as_needed_and_never_past_legible() {
        let natural = 1000.0;
        assert!((fit_factor(natural, 1600.0) - 1.0).abs() < f32::EPSILON);
        assert!((fit_factor(natural, 1000.0) - 1.0).abs() < f32::EPSILON);
        assert!((fit_factor(natural, 800.0) - 0.8).abs() < 1e-6);
        assert!((fit_factor(natural, 100.0) - 0.5).abs() < f32::EPSILON);
        assert!((fit_factor(0.0, 100.0) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn deck_zoom_steps_from_what_fitting_amounts_to() {
        let fit = DeckZoom::Fit;
        assert_eq!(fit.stepped(Step::In, 83.0), DeckZoom::Percent(90));
        assert_eq!(fit.stepped(Step::Out, 83.0), DeckZoom::Percent(80));
        assert_eq!(fit.stepped(Step::In, 100.0), DeckZoom::Percent(110));
        assert_eq!(
            DeckZoom::Percent(125).stepped(Step::Reset, 60.0),
            DeckZoom::Fit
        );
        assert_eq!(
            DeckZoom::Percent(200).stepped(Step::In, 60.0),
            DeckZoom::Percent(200)
        );
        assert!(!DeckZoom::Percent(200).can_step(Step::In, 60.0));
        assert!(DeckZoom::Percent(200).can_step(Step::Out, 60.0));
        assert!(!DeckZoom::Fit.can_step(Step::Reset, 60.0));
    }

    #[test]
    fn stored_levels_are_brought_within_the_ladder() {
        assert_eq!(DeckZoom::Percent(5).clamped(), DeckZoom::Percent(50));
        assert_eq!(DeckZoom::Percent(999).clamped(), DeckZoom::Percent(200));
        assert_eq!(DeckZoom::Percent(125).clamped(), DeckZoom::Percent(125));
    }

    #[test]
    fn levels_are_named_for_the_menu() {
        assert_eq!(DeckZoom::Fit.label(), "Fit");
        assert_eq!(DeckZoom::Percent(90).label(), "90%");
        assert!((DeckZoom::Percent(125).factor(1000.0, 100.0) - 1.25).abs() < f32::EPSILON);
    }

    #[test]
    fn a_wheel_steps_by_whole_notches_and_keeps_the_rest() {
        let mut wheel = Wheel::default();
        assert_eq!(wheel.turn(1.0), [Step::In]);
        assert_eq!(wheel.turn(-2.0), [Step::Out, Step::Out]);
        // A touchpad: fifteen pixels at a time, half a notch each.
        let half = 15.0 / Wheel::PIXELS_PER_NOTCH;
        assert_eq!(wheel.turn(half), []);
        assert_eq!(wheel.turn(half), [Step::In]);
        assert_eq!(wheel.turn(half), []);
        wheel.rest();
        assert_eq!(wheel.turn(half), [], "a turn let go of starts over");
    }
}

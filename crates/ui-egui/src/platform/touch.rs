//! Fingers on the pages, read as every phone's PDF viewer reads them.
//!
//! egui turns the first finger into a mouse, so on a page a finger did what a mouse's drag does: it
//! selected text, and nothing scrolled. Where the interface is made for fingers
//! ([`crate::PdfCraftApp::touch`]), a touch that starts on the pages becomes this instead, before
//! egui reads the frame's input:
//!
//! - one finger moves the page, and it glides on when flicked; with a tool that draws, it draws;
//! - two fingers zoom about the point between them, and move the page, whatever the tool;
//! - a tap is a click, and a second one zooms in there, or back to the page's width;
//! - a long press selects the word, and more as the finger moves on; off the text it opens the
//!   menu a right click does, and in Organize it picks the page up;
//! - a handle at either end of the selected text moves that end.
//!
//! Everything it makes is input the pages already take from a mouse or a touchpad (the wheel with
//! its phases, a pinch, a click), so scrolling, gliding and single-page turning stay in one place.
//! A touch anywhere else (a panel, a menu, a bar over the page) is left as egui has it.

use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchId, TouchPhase, Vec2};

/// How far, in points, a finger wanders in a tap or a long press.
const STILL: f32 = 10.0;
/// Seconds until a finger that hasn't moved is a long press: Android's own.
const LONG_PRESS: f64 = 0.4;
/// Seconds a drawing tool waits for the second finger of a pinch before it starts a mark.
const SECOND_FINGER: f64 = 0.08;
/// Seconds from one tap's end to the next one's start, and points between them, in a double tap.
const DOUBLE_TAP: f64 = 0.3;
const DOUBLE_TAP_APART: f32 = 40.0;

/// What a finger put down at a point is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Under {
    /// Not the pages: egui's own reading stands.
    Elsewhere,
    /// The pages with a tool that reads. A long press takes `held`.
    Page { held: Held },
    /// What a drag acts on at once: a tool that draws, the selected comment.
    Drag,
    /// A handle of the selected text: its first glyph's (`start`) or its last one's.
    SelectionEnd { start: bool },
}

/// What a long press does on the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    /// Selects the word there.
    Word,
    /// Picks the page up (Organize).
    PickUp,
    /// Opens the menu.
    Menu,
}

/// What a touch asks of the pages that no mouse event says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ask {
    /// The next press here is a double click's second.
    Word(Pos2),
    /// A double tap.
    ToggleZoom(Pos2),
    /// The selected text's end moves here.
    MoveSelectionEnd { start: bool, to: Pos2 },
    /// Android took the touch away (its own gesture, a call): what it was doing isn't done, and the
    /// mouse button is up without a release ([`abandon_press`]).
    Abandon,
}

/// Lets go of the mouse button without the release that would finish what it was doing. Only
/// before egui reads the frame's input: `stop_dragging` marks the drag as stopped in the frame
/// before, which that replaces, so nothing sees a release, a click or a drop.
pub(crate) fn abandon_press(ctx: &egui::Context) {
    ctx.input_mut(|i| i.pointer = Default::default());
    ctx.stop_dragging();
    egui::DragAndDrop::clear_payload(ctx);
}

/// Takes back a press that this pass would still have brought.
fn drop_held_press(events: &mut Vec<Event>) {
    let last = events.iter().rposition(|e| matches!(e, Event::PointerButton { button: PointerButton::Primary, .. }));
    if let Some(at) = last.filter(|&at| matches!(events[at], Event::PointerButton { pressed: true, .. })) {
        events.remove(at);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Gesture {
    #[default]
    None,
    /// One finger, not yet a tap, a drag or a long press.
    Waiting {
        under: Under,
        from: Pos2,
        since: f64,
    },
    /// One finger moves the page.
    Scroll,
    /// Two fingers: how far apart they are, and the point between them.
    Pinch {
        apart: f32,
        centre: Pos2,
    },
    /// The mouse button is down under the finger.
    Press,
    SelectionEnd {
        start: bool,
    },
    /// Done; the rest of the touch means nothing.
    Over,
    /// egui's.
    Elsewhere,
}

#[derive(Default)]
pub(crate) struct Touch {
    gesture: Gesture,
    fingers: Vec<(TouchId, Pos2)>,
    last_tap: Option<(f64, Pos2)>,
    /// The pointer was left on the page for one pass, to scroll or click there.
    leaves: bool,
    /// A touch that may hold the mouse button was cancelled in this pass.
    cancelled: bool,
}

fn wheel(phase: TouchPhase, delta: Vec2) -> Event {
    Event::MouseWheel { unit: MouseWheelUnit::Point, delta, phase, modifiers: Modifiers::NONE, source: MouseWheelSource::Trackpad }
}

fn button(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }
}

impl Touch {
    /// Turns this pass's touches on the pages into what the pages read. `under` says what is at a
    /// point. The time to come back at, if the finger stays as it is, is in the result.
    pub(crate) fn read(&mut self, events: &mut Vec<Event>, now: f64, under: impl Fn(Pos2) -> Under) -> (Vec<Ask>, Option<f64>) {
        let mut asks = Vec::new();
        let mut out = Vec::with_capacity(events.len());
        if std::mem::take(&mut self.leaves) && self.fingers.is_empty() {
            out.push(Event::PointerGone);
        }
        for event in std::mem::take(events) {
            match event {
                Event::Touch { id, phase, pos, .. } => {
                    // Down twice: the finger's end never came. It mustn't stay down for ever, or
                    // every touch after it is a second finger's.
                    if phase == TouchPhase::Start
                        && self.fingers.iter().any(|(finger, _)| *finger == id)
                        && self.mine(id, TouchPhase::Cancel, pos, &under)
                    {
                        self.finger(id, TouchPhase::Cancel, pos, now, &under, &mut out, &mut asks);
                    }
                    if self.mine(id, phase, pos, &under) {
                        self.finger(id, phase, pos, now, &under, &mut out, &mut asks);
                    } else {
                        out.push(event);
                    }
                }
                // egui-winit follows the first finger with the mouse: not over the pages.
                Event::PointerMoved(_) | Event::PointerButton { .. } | Event::PointerGone if self.owns() || self.leaves => {}
                event => out.push(event),
            }
            if std::mem::take(&mut self.cancelled) {
                drop_held_press(&mut out);
                asks.push(Ask::Abandon);
            }
        }
        let wake = self.waited(now, &mut out, &mut asks);
        *events = out;
        (asks, wake)
    }

    fn owns(&self) -> bool {
        !matches!(self.gesture, Gesture::None | Gesture::Elsewhere)
    }

    /// Whether a touch event is this module's. One finger down elsewhere gives egui all that
    /// follow, until no finger is left.
    fn mine(&mut self, id: TouchId, phase: TouchPhase, pos: Pos2, under: impl Fn(Pos2) -> Under) -> bool {
        if self.gesture == Gesture::Elsewhere {
            match phase {
                TouchPhase::Start => self.fingers.push((id, pos)),
                TouchPhase::End | TouchPhase::Cancel => self.fingers.retain(|(finger, _)| *finger != id),
                TouchPhase::Move => {}
            }
            if self.fingers.is_empty() {
                self.gesture = Gesture::None;
                self.cancelled = phase == TouchPhase::Cancel;
            }
            return false;
        }
        if self.gesture == Gesture::None && phase == TouchPhase::Start && under(pos) == Under::Elsewhere {
            self.gesture = Gesture::Elsewhere;
            self.fingers = vec![(id, pos)];
            return false;
        }
        self.owns() || phase == TouchPhase::Start
    }

    #[expect(clippy::too_many_arguments, reason = "one touch event and the lists it adds to")]
    fn finger(
        &mut self,
        id: TouchId,
        phase: TouchPhase,
        pos: Pos2,
        now: f64,
        under: &impl Fn(Pos2) -> Under,
        out: &mut Vec<Event>,
        asks: &mut Vec<Ask>,
    ) {
        match phase {
            TouchPhase::Start => {
                self.fingers.push((id, pos));
                match (self.gesture, self.fingers.as_slice()) {
                    (Gesture::None, _) => {
                        self.gesture = Gesture::Waiting { under: under(pos), from: pos, since: now };
                        out.push(Event::PointerMoved(pos));
                        // A finger put down stops the page gliding.
                        out.push(wheel(TouchPhase::Start, Vec2::ZERO));
                    }
                    (Gesture::Waiting { .. } | Gesture::Scroll, [(_, a), (_, b), ..]) => {
                        let (apart, centre) = (a.distance(*b), a.lerp(*b, 0.5));
                        out.push(Event::PointerMoved(centre));
                        self.gesture = Gesture::Pinch { apart, centre };
                    }
                    _ => {}
                }
            }
            TouchPhase::Move => {
                let Some(at) = self.fingers.iter().position(|(finger, _)| *finger == id) else { return };
                let before = std::mem::replace(&mut self.fingers[at].1, pos);
                self.moved(at, before, pos, out, asks);
            }
            TouchPhase::End | TouchPhase::Cancel => {
                let Some(at) = self.fingers.iter().position(|(finger, _)| *finger == id) else { return };
                self.fingers.remove(at);
                self.lifted(at, phase == TouchPhase::Cancel, pos, now, out, asks);
            }
        }
    }

    fn moved(&mut self, finger: usize, before: Pos2, pos: Pos2, out: &mut Vec<Event>, asks: &mut Vec<Ask>) {
        match self.gesture {
            Gesture::Waiting { under, from, .. } if from.distance(pos) > STILL => match under {
                Under::Drag => {
                    self.press(from, out);
                    out.push(Event::PointerMoved(pos));
                }
                Under::SelectionEnd { start } => {
                    self.gesture = Gesture::SelectionEnd { start };
                    asks.push(Ask::MoveSelectionEnd { start, to: pos });
                }
                _ => {
                    self.gesture = Gesture::Scroll;
                    out.push(Event::PointerMoved(pos));
                    out.push(wheel(TouchPhase::Move, pos - from));
                }
            },
            Gesture::Scroll => {
                out.push(Event::PointerMoved(pos));
                out.push(wheel(TouchPhase::Move, pos - before));
            }
            Gesture::Pinch { apart, centre } => {
                if let [(_, a), (_, b), ..] = self.fingers.as_slice() {
                    let (now_apart, now_centre) = (a.distance(*b), a.lerp(*b, 0.5));
                    out.push(Event::PointerMoved(now_centre));
                    out.push(wheel(TouchPhase::Move, now_centre - centre));
                    // Two fingers on one spot are no measure of anything.
                    if apart > STILL && now_apart > STILL {
                        out.push(Event::Zoom(now_apart / apart));
                    }
                    self.gesture = Gesture::Pinch { apart: now_apart, centre: now_centre };
                }
            }
            Gesture::Press if finger == 0 => out.push(Event::PointerMoved(pos)),
            Gesture::SelectionEnd { start } if finger == 0 => asks.push(Ask::MoveSelectionEnd { start, to: pos }),
            _ => {}
        }
    }

    fn lifted(&mut self, finger: usize, cancelled: bool, pos: Pos2, now: f64, out: &mut Vec<Event>, asks: &mut Vec<Ask>) {
        match self.gesture {
            Gesture::Waiting { under, since, .. } if !cancelled => {
                let double = self.last_tap.take().is_some_and(|(at, there)| since - at <= DOUBLE_TAP && there.distance(pos) <= DOUBLE_TAP_APART);
                if double && matches!(under, Under::Page { held: Held::Word | Held::Menu }) {
                    asks.push(Ask::ToggleZoom(pos));
                } else {
                    self.last_tap = Some((now, pos));
                    out.extend([button(pos, PointerButton::Primary, true), button(pos, PointerButton::Primary, false)]);
                }
            }
            // The page glides on from the wheel's end.
            Gesture::Scroll => out.push(wheel(if cancelled { TouchPhase::Cancel } else { TouchPhase::End }, Vec2::ZERO)),
            Gesture::Pinch { .. } if self.fingers.len() == 1 => {
                self.gesture = Gesture::Scroll;
                out.push(Event::PointerMoved(self.fingers[0].1));
                out.push(wheel(TouchPhase::Start, Vec2::ZERO));
                return;
            }
            Gesture::Pinch { .. } if self.fingers.len() > 1 => {
                let (a, b) = (self.fingers[0].1, self.fingers[1].1);
                self.gesture = Gesture::Pinch { apart: a.distance(b), centre: a.lerp(b, 0.5) };
                return;
            }
            Gesture::Press if finger == 0 => {
                if cancelled {
                    self.cancelled = true;
                } else {
                    out.push(button(pos, PointerButton::Primary, false));
                }
                self.gesture = Gesture::Over;
            }
            _ => {}
        }
        if self.fingers.is_empty() {
            self.gesture = Gesture::None;
            self.leaves = true;
        }
    }

    fn press(&mut self, at: Pos2, out: &mut Vec<Event>) {
        self.gesture = Gesture::Press;
        out.push(Event::PointerMoved(at));
        out.push(button(at, PointerButton::Primary, true));
    }

    /// What a finger that stays still becomes with time, and when.
    fn waited(&mut self, now: f64, out: &mut Vec<Event>, asks: &mut Vec<Ask>) -> Option<f64> {
        let Gesture::Waiting { under, from, since } = self.gesture else { return self.leaves.then_some(0.0) };
        let due = if under == Under::Drag { SECOND_FINGER } else { LONG_PRESS };
        if now - since < due {
            return Some(since + due - now);
        }
        match under {
            Under::Drag | Under::Page { held: Held::PickUp } => self.press(from, out),
            Under::Page { held: Held::Word } => {
                asks.push(Ask::Word(from));
                self.press(from, out);
            }
            Under::Page { held: Held::Menu } => {
                out.extend([button(from, PointerButton::Secondary, true), button(from, PointerButton::Secondary, false)]);
                self.gesture = Gesture::Over;
            }
            Under::SelectionEnd { .. } | Under::Elsewhere => return None,
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{TouchDeviceId, pos2, vec2};

    const READING: Under = Under::Page { held: Held::Word };

    fn touch(finger: u64, phase: TouchPhase, x: f32, y: f32) -> Event {
        Event::Touch { device_id: TouchDeviceId(1), id: TouchId(finger), phase, pos: pos2(x, y), force: None }
    }

    /// What the pages get of one pass.
    fn pass(touch: &mut Touch, now: f64, under: Under, events: &[Event]) -> (Vec<Event>, Vec<Ask>) {
        let mut events = events.to_vec();
        let (asks, _) = touch.read(&mut events, now, |_| under);
        (events, asks)
    }

    fn scrolled(events: &[Event]) -> Vec2 {
        events
            .iter()
            .filter_map(|e| if let Event::MouseWheel { delta, .. } = e { Some(*delta) } else { None })
            .fold(Vec2::ZERO, |sum, delta| sum + delta)
    }

    fn presses(events: &[Event]) -> Vec<(PointerButton, bool)> {
        events.iter().filter_map(|e| if let Event::PointerButton { button, pressed, .. } = e { Some((*button, *pressed)) } else { None }).collect()
    }

    #[test]
    fn one_finger_moves_the_page_and_lets_it_glide() {
        let mut t = Touch::default();
        pass(&mut t, 0.0, READING, &[touch(1, TouchPhase::Start, 100.0, 300.0), button(pos2(100.0, 300.0), PointerButton::Primary, true)]);
        let (first, _) = pass(&mut t, 0.02, READING, &[touch(1, TouchPhase::Move, 100.0, 270.0)]);
        let (second, _) = pass(&mut t, 0.04, READING, &[touch(1, TouchPhase::Move, 100.0, 240.0)]);
        assert_eq!(scrolled(&first) + scrolled(&second), vec2(0.0, -60.0), "all of the finger's way, from where it was put down");
        let (end, _) = pass(&mut t, 0.05, READING, &[touch(1, TouchPhase::End, 100.0, 240.0), Event::PointerGone]);
        assert!(end.iter().any(|e| matches!(e, Event::MouseWheel { phase: TouchPhase::End, .. })));
        assert!(!end.contains(&Event::PointerGone), "the pages glide only with the pointer over them");
        assert!(pass(&mut t, 0.06, READING, &[]).0.contains(&Event::PointerGone));
        for events in [first, second, end] {
            assert_eq!(presses(&events), [], "nothing is selected or drawn");
        }
    }

    #[test]
    fn a_tap_clicks_and_a_second_one_zooms() {
        let mut t = Touch::default();
        pass(&mut t, 0.0, READING, &[touch(1, TouchPhase::Start, 50.0, 50.0)]);
        let (tap, asks) = pass(&mut t, 0.1, READING, &[touch(1, TouchPhase::End, 52.0, 50.0)]);
        assert_eq!(presses(&tap), [(PointerButton::Primary, true), (PointerButton::Primary, false)]);
        assert_eq!(asks, []);
        pass(&mut t, 0.2, READING, &[touch(2, TouchPhase::Start, 55.0, 50.0)]);
        let (second, asks) = pass(&mut t, 0.25, READING, &[touch(2, TouchPhase::End, 55.0, 50.0)]);
        assert_eq!(presses(&second), []);
        assert_eq!(asks, [Ask::ToggleZoom(pos2(55.0, 50.0))]);
        // How long the second tap itself takes doesn't count, only the time between them.
        for (start, zooms) in [(1.35, true), (2.0, false)] {
            let mut t = Touch::default();
            pass(&mut t, 1.0, READING, &[touch(1, TouchPhase::Start, 50.0, 50.0)]);
            pass(&mut t, 1.1, READING, &[touch(1, TouchPhase::End, 50.0, 50.0)]);
            pass(&mut t, start, READING, &[touch(2, TouchPhase::Start, 50.0, 50.0)]);
            let (_, asks) = pass(&mut t, start + 0.2, READING, &[touch(2, TouchPhase::End, 50.0, 50.0)]);
            assert_eq!(!asks.is_empty(), zooms, "{start}");
        }
    }

    #[test]
    fn two_fingers_zoom_and_move_with_any_tool() {
        for under in [READING, Under::Drag] {
            let mut t = Touch::default();
            pass(&mut t, 0.0, under, &[touch(1, TouchPhase::Start, 100.0, 100.0)]);
            pass(&mut t, 0.05, under, &[touch(2, TouchPhase::Start, 200.0, 100.0)]);
            let (out, _) = pass(&mut t, 0.1, under, &[touch(2, TouchPhase::Move, 300.0, 100.0)]);
            assert!(out.contains(&Event::Zoom(2.0)), "{out:?}");
            assert_eq!(scrolled(&out), vec2(50.0, 0.0), "the point between the fingers moved so far");
            // One finger lifts, and the other goes on moving the page.
            pass(&mut t, 0.2, under, &[touch(1, TouchPhase::End, 100.0, 100.0)]);
            let (on, _) = pass(&mut t, 0.3, under, &[touch(2, TouchPhase::Move, 300.0, 130.0)]);
            assert_eq!((scrolled(&on), presses(&on)), (vec2(0.0, 30.0), vec![]));
        }
    }

    #[test]
    fn a_long_press_selects_a_word_and_then_more() {
        let mut t = Touch::default();
        pass(&mut t, 0.0, READING, &[touch(1, TouchPhase::Start, 50.0, 50.0)]);
        let (held, asks) = pass(&mut t, 0.5, READING, &[]);
        assert_eq!((presses(&held), asks), (vec![(PointerButton::Primary, true)], vec![Ask::Word(pos2(50.0, 50.0))]));
        let (more, _) = pass(&mut t, 0.6, READING, &[touch(1, TouchPhase::Move, 90.0, 50.0)]);
        assert_eq!((scrolled(&more), more.contains(&Event::PointerMoved(pos2(90.0, 50.0)))), (Vec2::ZERO, true));
        let (end, _) = pass(&mut t, 0.7, READING, &[touch(1, TouchPhase::End, 90.0, 50.0)]);
        assert_eq!(presses(&end), [(PointerButton::Primary, false)]);
    }

    #[test]
    fn a_long_press_off_the_text_is_a_right_click() {
        let mut t = Touch::default();
        let under = Under::Page { held: Held::Menu };
        pass(&mut t, 0.0, under, &[touch(1, TouchPhase::Start, 50.0, 50.0)]);
        assert_eq!(presses(&pass(&mut t, 0.5, under, &[]).0), [(PointerButton::Secondary, true), (PointerButton::Secondary, false)]);
        assert_eq!(presses(&pass(&mut t, 0.6, under, &[touch(1, TouchPhase::End, 50.0, 50.0)]).0), []);
    }

    #[test]
    fn a_drawing_tool_draws_from_where_the_finger_was_put_down() {
        let mut t = Touch::default();
        pass(&mut t, 0.0, Under::Drag, &[touch(1, TouchPhase::Start, 10.0, 10.0)]);
        let (out, _) = pass(&mut t, 0.02, Under::Drag, &[touch(1, TouchPhase::Move, 40.0, 10.0)]);
        assert_eq!(
            out,
            [Event::PointerMoved(pos2(10.0, 10.0)), button(pos2(10.0, 10.0), PointerButton::Primary, true), Event::PointerMoved(pos2(40.0, 10.0))]
        );
    }

    #[test]
    fn a_cancelled_touch_lets_go_of_what_it_held() {
        // Android's own Back swipe takes the finger over: no release, which would finish the mark.
        let mut t = Touch::default();
        pass(&mut t, 0.0, Under::Drag, &[touch(1, TouchPhase::Start, 10.0, 10.0)]);
        pass(&mut t, 0.02, Under::Drag, &[touch(1, TouchPhase::Move, 40.0, 10.0)]);
        let (out, asks) = pass(&mut t, 0.04, Under::Drag, &[touch(1, TouchPhase::Cancel, 40.0, 10.0)]);
        assert_eq!((presses(&out), asks), (vec![], vec![Ask::Abandon]));
        // Within one pass the press never comes, and an earlier tap's click stays.
        let tap = [touch(2, TouchPhase::Start, 90.0, 90.0), touch(2, TouchPhase::End, 90.0, 90.0)];
        let drag = [touch(3, TouchPhase::Start, 10.0, 10.0), touch(3, TouchPhase::Move, 40.0, 10.0), touch(3, TouchPhase::Cancel, 40.0, 10.0)];
        let (out, asks) = pass(&mut t, 0.06, Under::Drag, &[tap.as_slice(), &drag].concat());
        assert_eq!((presses(&out), asks), (vec![(PointerButton::Primary, true), (PointerButton::Primary, false)], vec![Ask::Abandon]));
        // egui presses for a touch elsewhere, and doesn't let go of it either.
        pass(&mut t, 0.1, Under::Elsewhere, &[touch(4, TouchPhase::Start, 5.0, 5.0), button(pos2(5.0, 5.0), PointerButton::Primary, true)]);
        assert_eq!(pass(&mut t, 0.12, Under::Elsewhere, &[touch(4, TouchPhase::Cancel, 5.0, 5.0)]).1, [Ask::Abandon]);
        // A scroll holds nothing.
        pass(&mut t, 0.2, READING, &[touch(5, TouchPhase::Start, 50.0, 50.0)]);
        pass(&mut t, 0.22, READING, &[touch(5, TouchPhase::Move, 50.0, 90.0)]);
        assert_eq!(pass(&mut t, 0.24, READING, &[touch(5, TouchPhase::Cancel, 50.0, 90.0)]).1, []);
    }

    #[test]
    fn a_finger_whose_end_was_lost_does_not_stay_down() {
        for under in [READING, Under::Elsewhere] {
            let mut t = Touch::default();
            // The same finger is put down twice and lifted once.
            pass(&mut t, 0.0, under, &[touch(0, TouchPhase::Start, 50.0, 50.0), touch(0, TouchPhase::Start, 50.0, 50.0)]);
            pass(&mut t, 0.1, under, &[touch(0, TouchPhase::End, 50.0, 50.0)]);
            pass(&mut t, 1.0, READING, &[touch(0, TouchPhase::Start, 50.0, 50.0)]);
            let (scroll, _) = pass(&mut t, 1.1, READING, &[touch(0, TouchPhase::Move, 50.0, 90.0)]);
            assert_eq!(scrolled(&scroll), vec2(0.0, 40.0), "one finger, not the second of two");
        }
    }

    #[test]
    fn a_touch_elsewhere_is_eguis_to_its_end() {
        let mut t = Touch::default();
        let start = [touch(1, TouchPhase::Start, 5.0, 5.0), button(pos2(5.0, 5.0), PointerButton::Primary, true)];
        assert_eq!(pass(&mut t, 0.0, Under::Elsewhere, &start).0, start);
        let end = [touch(1, TouchPhase::Move, 90.0, 5.0), touch(1, TouchPhase::End, 90.0, 5.0), Event::PointerGone];
        assert_eq!(pass(&mut t, 0.1, READING, &end).0, end);
        assert_eq!(pass(&mut t, 0.2, READING, &[touch(1, TouchPhase::Start, 5.0, 5.0)]).0.first(), Some(&Event::PointerMoved(pos2(5.0, 5.0))));
    }
}
